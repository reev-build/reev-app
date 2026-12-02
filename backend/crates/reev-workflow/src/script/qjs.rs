//! Embedded QuickJS runtime (cargo feature `quickjs`): the sandbox the stripped workflow script
//! executes in. Strict by construction (per the phase-2 decision):
//! - no `std`/`os`/FFI modules are registered — the script gets only the globals we inject, so
//!   there is no fs/net/process escape;
//! - memory limit, max stack size, and an interrupt handler bounding executed bytecode steps.
//!
//! This module currently provides the sandboxed evaluator the facade driver builds on; the
//! engine-driving facade (agent/ask/report/read with ticket suspension + replay) is the next
//! increment.

use crate::service::Diagnostic;
use rquickjs::{Context, Ctx, Runtime, Value};

/// Sandbox limits. Defaults: 16 MiB heap, 256 KiB stack, 1M bytecode-step interruptions.
#[derive(Debug, Clone, Copy)]
pub struct SandboxLimits {
    pub memory_bytes: usize,
    pub stack_bytes: usize,
    pub max_steps: u64,
}

impl Default for SandboxLimits {
    fn default() -> Self {
        SandboxLimits { memory_bytes: 16 * 1024 * 1024, stack_bytes: 256 * 1024, max_steps: 1_000_000 }
    }
}

#[derive(Debug)]
pub enum EvalOutcome {
    /// The script (and every runnable promise job) completed; the completion value as JSON.
    Done(serde_json::Value),
    /// A promise stayed pending after the job queue emptied (a facade call awaiting an
    /// external answer). The facade driver resolves it by replaying with the journaled outcome.
    Parked,
    /// A JS exception (QuickJS error text).
    Throw(String),
}

/// Evaluate `js` (already type-stripped) as an async IIFE in a fresh sandboxed runtime, then run
/// every runnable promise job. `globals` are injected as read/write global bindings (facade shim
/// entry points); values must already be valid JS expressions (`"null"`, `"42"`, ...).
pub fn eval_sandboxed(js: &str, limits: SandboxLimits, globals: &[(&str, &str)]) -> Result<EvalOutcome, Diagnostic> {
    let rt = Runtime::new().map_err(|e| diag(&format!("quickjs runtime: {e}")))?;
    rt.set_memory_limit(limits.memory_bytes);
    rt.set_max_stack_size(limits.stack_bytes);
    let steps = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let max = limits.max_steps;
    let steps2 = steps.clone();
    rt.set_interrupt_handler(Some(Box::new(move || steps2.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= max)));
    let ctx = Context::full(&rt).map_err(|e| diag(&format!("quickjs context: {e}")))?;
    let outcome = ctx.with(|ctx| {
        for (name, expr) in globals {
            if let Ok(v) = ctx.eval::<Value, _>((*expr).as_bytes()) {
                let _ = ctx.globals().set(*name, v);
            }
        }
        let wrapped = format!("(async () => {{\n{js}\n}})()");
        let result = ctx.eval::<Value, _>(wrapped.as_bytes());
        // Run every runnable promise job. A job that throws stops the drain; the
        // exception is recovered as the outcome. A promise still pending after the
        // queue empties is Parked: the facade driver (stage 7) resolves it via replay.
        let drained: Result<(), String> = match ctx.drain_jobs() {
            Ok(()) => Ok(()),
            Err(je) => match je.into_value(&ctx).ok().and_then(|v| rquickjs::Exception::from_value(v).ok()) {
                Some(ex) => Err(ex.message().unwrap_or_else(|| "job exception".to_string())),
                None => Err("job exception".to_string()),
            }
        };
        match result {
            Err(rquickjs::Error::Exception) => EvalOutcome::Throw(catch(&ctx)),
            Err(e) => EvalOutcome::Throw(format!("{e}")),
            Ok(v) => match v.as_promise() {
                Some(p) => match p.result::<Value>() {
                    Some(Ok(v)) => EvalOutcome::Done(js_to_json(v)),
                    Some(Err(rquickjs::Error::Exception)) => EvalOutcome::Throw(catch(&ctx)),
                    Some(Err(e)) => EvalOutcome::Throw(format!("{e}")),
                    None => match drained {
                        Ok(()) => EvalOutcome::Parked,
                        Err(msg) => EvalOutcome::Throw(msg),
                    },
                },
                None => match drained {
                    Ok(()) => EvalOutcome::Done(js_to_json(v)),
                    Err(msg) => EvalOutcome::Throw(msg),
                },
            },
        }
    });
    Ok(outcome)
}

/// The pending exception's message, with stack when available.
pub fn catch(ctx: &Ctx<'_>) -> String {
    match rquickjs::Exception::from_value(ctx.catch()) {
        Ok(ex) => {
            let msg = ex.message().unwrap_or_default();
            match ex.stack() {
                Some(s) => format!("{msg}\n{s}"),
                None => msg,
            }
        }
        Err(_) => "uncaught exception".to_string(),
    }
}

/// Recursive JS -> JSON conversion (rquickjs 0.15 has no serde bridge; objects become JSON
/// objects, unsupported leaves — functions, undefined, symbols — become `Null`).
pub fn js_to_json(v: Value<'_>) -> serde_json::Value {
    use serde_json::json;
    if v.is_null() || v.is_undefined() {
        return serde_json::Value::Null;
    }
    if let Some(b) = v.as_bool() {
        return json!(b);
    }
    if let Some(i) = v.as_int() {
        return json!(i);
    }
    if let Some(n) = v.as_number() {
        // whole numbers stay integers (JSON.parse and arithmetic can yield float-typed ones)
        if n.fract() == 0.0 && n.abs() < 9.0e15 {
            return json!(n as i64);
        }
        return serde_json::Number::from_f64(n).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null);
    }
    if let Some(s) = v.as_string().and_then(|s| s.to_string().ok()) {
        return json!(s);
    }
    if let Some(a) = v.as_array() {
        let mut out = vec![];
        for i in 0..a.len() {
            out.push(a.get::<Value>(i).map(js_to_json).unwrap_or(serde_json::Value::Null));
        }
        return json!(out);
    }
    if let Some(o) = v.as_object() {
        if o.is_function() {
            return serde_json::Value::Null;
        }
        let mut m = serde_json::Map::new();
        for k in o.keys::<String>().flatten() {
            if let Ok(val) = o.get::<_, Value>(&k) {
                m.insert(k, js_to_json(val));
            }
        }
        return serde_json::Value::Object(m);
    }
    serde_json::Value::Null
}

fn diag(message: &str) -> Diagnostic {
    Diagnostic { line: 0, column: 0, message: message.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_and_drains_promises() {
        let js = "const a = await Promise.resolve(21); return a * 2;";
        match eval_sandboxed(js, SandboxLimits::default(), &[]).unwrap() {
            EvalOutcome::Done(v) => assert_eq!(v, serde_json::json!(42)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn no_fs_no_net_no_process() {
        // QuickJS ships no std/os bindings by default: these must all be undefined.
        let js = "return [typeof std, typeof os, typeof require, typeof process, typeof fetch];";
        match eval_sandboxed(js, SandboxLimits::default(), &[]).unwrap() {
            EvalOutcome::Done(v) => assert_eq!(v, serde_json::json!(["undefined", "undefined", "undefined", "undefined", "undefined"])),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn infinite_loop_hits_the_step_limit() {
        let js = "for (;;) {}";
        let out = eval_sandboxed(js, SandboxLimits { max_steps: 10_000, ..Default::default() }, &[]).unwrap();
        match out {
            EvalOutcome::Throw(_) => {} // interrupt raises an internal error
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn memory_limit_aborts_allocation() {
        let js = "let a = []; for (let i = 0; i < 1e6; i++) a.push(new Array(1000).fill(i));";
        let out = eval_sandboxed(js, SandboxLimits { memory_bytes: 2 * 1024 * 1024, max_steps: 10_000_000, ..Default::default() }, &[]).unwrap();
        assert!(matches!(out, EvalOutcome::Throw(_)), "{out:?}");
    }

    #[test]
    fn exceptions_surface_the_message() {
        let js = "throw new Error('boom مرحبا');";
        match eval_sandboxed(js, SandboxLimits::default(), &[]).unwrap() {
            EvalOutcome::Throw(m) => assert!(m.contains("boom"), "{m}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn injected_globals_are_visible() {
        let js = "return ANSWER + 1;";
        match eval_sandboxed(js, SandboxLimits::default(), &[("ANSWER", "41")]).unwrap() {
            EvalOutcome::Done(v) => assert_eq!(v, serde_json::json!(42)),
            other => panic!("{other:?}"),
        }
    }
}
