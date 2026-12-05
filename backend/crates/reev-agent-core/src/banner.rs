//! UI banner payloads for context events. The UI renders `text[lang]` (Arabic first) and keeps `code` and
//! `params` for its own localisation. Shape (inside `session.updated.detail.banner`):
//! `{"id", "level": "info", "code", "text": {"ar", "en"}, "params": {...}, "dismissible": true}`.
use serde_json::{json, Value};

fn reason_ar(reason: &str) -> &'static str {
    match reason {
        "window" => "لأن النافذة قربت تتملي",
        "cacheCold" => "لأن الكاش بقى بارد",
        _ => "لأن ده أوفر من إعادة الكتابة",
    }
}
fn reason_en(reason: &str) -> &'static str {
    match reason {
        "window" => "the context window was nearly full",
        "cacheCold" => "the prompt cache had gone cold",
        _ => "it costs less than rewriting",
    }
}

/// Old tool results were cleared from the model's view (`context.cleared`).
pub fn context_cleared(turn_id: &str, cleared: u64, tokens_removed: u64, reason: &str) -> Value {
    json!({
        "id": format!("context.cleared:{turn_id}"), "level": "info", "code": "context_cleared", "dismissible": true,
        "text": {
            "ar": format!("تم مسح {cleared} نتيجة أداة قديمة (حوالي {tokens_removed} توكن) {}. المحادثة نفسها ما اتغيرتش.", reason_ar(reason)),
            "en": format!("Cleared {cleared} old tool result(s) (about {tokens_removed} tokens) because {}. The conversation itself is unchanged.", reason_en(reason)),
        },
        "params": {"cleared": cleared, "tokensRemoved": tokens_removed, "reason": reason},
    })
}

/// The answer hit the model's output limit and was cut off (`turn.notice`, code `max_tokens`).
/// An explanation, not an error: the turn ended normally, the reply is just incomplete.
pub fn max_tokens(turn_id: &str, limit: Option<u64>) -> Value {
    // The number is what makes the banner actionable: "cut off" without "at what" leaves the user stuck.
    let (ar, en) = match limit {
        Some(n) => (
            format!("الرد اتقطع لأنه وصل لأقصى طول للرد ({n} توكن). لو طلبت حاجة أقصر، أو رفعت الحد، هتقدر تكمّل الباقي."),
            format!("The answer was cut off because it reached the output limit ({n} tokens). A shorter request, or a higher limit, will get you the rest."),
        ),
        None => (
            "الرد اتقطع لأنه وصل لأقصى طول للرد. لو طلبت حاجة أقصر، أو رفعت الحد، هتقدر تكمّل الباقي.".to_string(),
            "The answer was cut off because it reached the output limit. A shorter request, or a higher limit, will get you the rest.".to_string(),
        ),
    };
    json!({
        "id": format!("turn.maxTokens:{turn_id}"), "level": "warning", "code": "max_tokens", "dismissible": true,
        "text": {"ar": ar, "en": en},
        "params": {
            "limit": limit,
            // The way out of a cut-off, as a descriptor rather than a sentence: the app renders a button
            // for it and calls the engine method it names. User-initiated by construction - the engine
            // never fires this method itself, so nothing can continue a turn the user did not ask to
            // continue.
            "action": {
                "id": "continue",
                "label": {"ar": "كمّل الرد", "en": "Continue"},
                "method": "session/continue",
            },
        },
    })
}

/// The provider stopped on a content filter or a refusal (`turn.notice`, code `refusal`).
pub fn refusal(turn_id: &str) -> Value {
    json!({
        "id": format!("turn.refusal:{turn_id}"), "level": "warning", "code": "refusal", "dismissible": true,
        "text": {
            "ar": "المزوّد وقف الرد (رفض أو فلتر محتوى)، فاللي ظاهر مش رد كامل.",
            "en": "The provider stopped the answer (a refusal or a content filter), so what you see is not a complete reply.",
        },
        "params": {},
    })
}

/// Older history was retrieved and added to this turn's request (`history.context`).
pub fn history_context(turn_id: &str, bytes: u64) -> Value {
    json!({
        "id": format!("history.context:{turn_id}"), "level": "info", "code": "history_context", "dismissible": true,
        "text": {
            "ar": format!("اتضاف للطلب سياق قديم من المحادثة ({bytes} بايت) عشان المحادثة طويلة."),
            "en": format!("Older conversation context ({bytes} bytes) was added to this request because the conversation is long."),
        },
        "params": {"bytes": bytes},
    })
}

/// The project instruction files changed on disk since the session's first turn (`instructions.changed`).
pub fn instructions_changed(turn_id: &str) -> Value {
    json!({
        "id": format!("instructions.changed:{turn_id}"), "level": "info", "code": "instructions_changed", "dismissible": true,
        "text": {
            "ar": "تعليمات المشروع (CLAUDE.md / AGENTS.md) اتغيرت من ساعة ما بدأت الجلسة. الجلسة دي لسه شغالة بالنسخة القديمة، افتح جلسة جديدة عشان تاخد التعديل.",
            "en": "The project instructions (CLAUDE.md / AGENTS.md) changed since this session started. This session keeps the old text; start a new session to use the update.",
        },
        "params": {},
    })
}
