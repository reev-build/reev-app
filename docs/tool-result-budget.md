# Tool result budgets: what the model must be told when output is cut

A requirement, not a design. It says what each tool needs capped, what the preview must contain, and
the exact line the model reads in place of the body. Where the store lives, what it is named, and how
it is swept belong to the agent-loop row; this file states what the tools need from it.

## The one rule that outranks the rest

**A refusal is never truncated and never stored.** That rule needs a site, not a flag: `is_error` in
this port covers two different things. It applies to the refusal paths - the `Err` arm at
`reev-agent-tools/src/lib.rs:883-892` and the early returns at `:805`, `:821`, `:831`, `:834`, `:839`, `:846` -
and it does **not** apply to a command that ran and failed, where `bash.rs:827` sets
`is_error = status != "completed"`. A failing test run with 1 MB of output is ordinary output: stored if
over the trigger, previewed if stored. Keying the rule on the flag would send that 1 MB inline, which is
the blowup the budget exists to prevent.

## What the code does today

Three stages run on every successful result, in this order (`lib.rs:854-892`): scrub (`:865`), trim
(`:866` - `trim_command_output` for Bash, `trim_output` for everything else), then
`result_budget::apply` (`:875`).

**The contract's byte budgets mostly do not operate.** Bash declares `max_output_tokens = 8000`
(`bash.rs:830-832`), and the trim's character ceiling is `8000 * 3.3 = 26,400`
(`reev-context/src/lib.rs:95`). Bash's contract budget is 30,000 bytes. 26,400 < 30,000, so
`apply` receives text that is always already under its budget and returns it untouched - for any input
whatsoever. This is a constant, not a measurement: no input can make the condition true. The 30,000 in
`tools.json` for Bash describes a budget that cannot fire.

**The artifact branch is not ported** (`result_budget.rs:9-11`), so every `strategy: "artifact"` tool
falls back to truncate-with-suffix. `Budget::from_contract` (`:42-50`) reads `preview.direction` but not
`preview.maxBytes`, so a declared preview size is ignored and the preview is whatever survived.

**A kept line longer than 400 characters is clipped to fit the budget, and the footer names it.** The
clip is at `reev-context/src/lib.rs:156` and the footer that counts it at `:170`: a 1,000,000-character
single-line result reaches the model as 400 characters followed by `[0 of 1 lines omitted; 999600
characters clipped from 1 long line(s); rerun with a filter such as grep or tail to see more]`. Before
that fix the same result arrived with a footer that counted lines only, so the marker beside the cut
said nothing had been lost. This is Bash-only. The generic trim names its own cut by unit
(`reev-context/src/lib.rs:258`: `[... N characters omitted (M chars total) ...]` when it filled by
character). Both are still footer-level: neither marks the clip inline where it happens, because that
would change the text of every kept long line, and the envelope below is where the cut belongs once a
file holds the rest.

**Changed since this paragraph was first written.** The generic trim used to lose the beginning of a
long line whenever a short line came before it: the head was filled with the frontmatter, the long line
was left to the tail, and only its end was filled in. Since `0c6290a6` it keeps that beginning too
(`reev-context/src/lib.rs:235`). A reader who learned the older behaviour from an earlier version of
this file is holding a fact that has changed.

## What the flags cannot see today

The per-result flags are computed by the tool, from its own match cap, before any envelope runs. Three
gaps follow from that, recorded here as current behaviour; the verdicts on each belong to the
loss-reporting row, not to this requirement.

- **Grep and Glob compute `truncated` from their own match caps** (`search_tools.rs:413`, `:515`, `:551`).
  A result shortened downstream by the trim or by `apply` still reports `false`.
- **`TaskOutput` carries two losses under one name**: bytes dropped from the head and lines collapsed as
  repeats both surface as `truncated`, so the flag says a loss happened and not which one.
- **The pipeline cuts text after the tool has built its meta** (`lib.rs:866`, `:875`) and updates no
  field on the way, so no flag at the tool level can describe that cut. The envelope's own line is the
  only place a pipeline cut can be reported honestly.

## What each tool loses, at the numbers it actually runs on

| tool | cap that operates | end kept | what the model loses today |
| --- | --- | --- | --- |
| Bash | none: the trim bounds it first | head + tail, gap named | nothing unbounded, and see below - this is the tool done right |
| js | 65,536 B contract budget | tail | same shape as Bash, no capture of its own |
| Grep | 20,000 B, from `apply` | head | matches later in walk order vanish; the result set is silently a prefix |
| Glob | 100,000 B, artifact fallback | head | paths later in walk order vanish, same silent-prefix shape |
| Agent, Task | 120,000 B, artifact fallback | head | the end of a long delegated result is lost |
| WebFetch | 100,000 B, artifact fallback | head | the end of a fetched page is lost |
| TaskOutput, GetWorkflowRun | 400,000 B, artifact fallback | head | same, at a larger cap |
| Read | 262,144 B, but Read bounds itself first: 25,000 tokens, whole lines | head | nothing silently: the range it returns is stated, and the rest is reached by offset |

Grep's silent prefix and a multiline match that printed its first line and dropped the rest are the same
failure: the model cannot tell a short answer from a cut one, so it reasons on a fragment as if it were
the whole.

## The four tools with no capture of their own

The four rows above with no capture - js, WebFetch, Agent, Task - are declared and pre-empted, and three
of them cannot be reached from `Registry::with_builtin()` at all. That distinction matters more than
their numbers: a budget declared on a path nothing can reach describes a surface that does not exist
there.

- **js** ships only with the embedded QuickJS runtime: `#[cfg(feature = "quickjs")]` at `lib.rs:660-662`.
  In a build without that feature the tool is not registered, and `Registry::execute` answers
  `Unknown tool: js` with `text_bytes=16, is_error=true` - measured on a harness rebuilt at this commit,
  so that is the tip tree refusing, not a stale binary.
- **WebFetch, Agent, Task** are not in `with_builtin()` at all. That registry is the local set - fs,
  search, repo_map, Bash and its task tools, ApplyPatch, AskUserQuestion, todo. Agent and Task need a
  model at runtime; WebFetch needs egress. They are reachable only through whatever registry the runtime
  assembles, which is not the one this file's arithmetic was checked against.

What the arithmetic says, as arithmetic and not as measurement: every one of the four declares a budget
its trim pre-empts, the way Bash's is pre-empted. Agent and Task override `max_output_tokens` with
`budget_tokens(contract)` = `max_output_bytes / 4` (`messaging.rs:23-25`), so 120,000 bytes gives 30,000
tokens and a trim ceiling of 99,000 characters. WebFetch and js declare no override (`web.rs`,
`jsrepl/tool.rs`), so they take the registry default of 8,000 tokens - a 26,400-character ceiling -
against declared budgets of 100,000 and 65,536 bytes. No input makes any of those four budgets fire.

Every constant above was read at this commit: the 8,000-token default (`lib.rs:626`), the 3.3
characters-per-token ceiling (`reev-context/src/lib.rs:95`), `budget_tokens`' division by four
(`messaging.rs:23-25`), and the four `maxModelBytes` values in `contract/tools.json`. None of the four
tools could be run, so nothing in this section is a measurement of what the model receives.

**Two vocabularies in one result.** Measured at `9c9833c0` through `Registry::execute_resolved`, so
everything after input preparation is the real pipeline. Grep, with a stub declaring no
`max_output_tokens` as the real tool does, was fed 60,060 bytes of Grep-shaped lines. The model received
20,000 bytes carrying the trim's `[... 432 lines omitted (60060 chars total) ...]` in the middle and the
resultBudget suffix at the end. The suffix reports `originalBytes=26466`: the trim produced 26,466 bytes
- 26,400 characters plus the 66-byte marker - and `apply` cut that to 20,000. Two cuts, two vocabularies,
one result; the count also proves the order, because only a suffix written after the trim can report the
pre-apply size.

The same run over Bash, with a stub declaring `Some(8000)` as the real tool does, was fed 1,100,035 bytes
and returned 14,590 bytes with no resultBudget string anywhere: the trim's marker was the only
vocabulary. That is within 30 bytes of the 14,620 bytes the real Bash tool returned on Dec 9, so the
pipeline behaves the same on both paths.

Two mutations, each red on the right assertion: deleting the `apply` call fails on the resultBudget
suffix, and replacing the trim with a pass-through fails on the trim's marker. The numbers are confirmed
by a failing test, not only by a passing one.

Both constants still stand at `1bb35e3e` - the registry default is 8,000 tokens (`lib.rs:626`), so the
ceiling is 26,400 characters (`reev-context/src/lib.rs:95`), and Grep's contract budget is 20,000 bytes
(`contract/tools.json`) - so these numbers carry forward rather than being re-measured here.

## Bash: a correction, not a deletion

Measured through our Bash tool, same machine, release profile:

| command output | reached the model | wall |
| --- | --- | --- |
| 1,236,950 bytes | 14,620 bytes | 34.7 ms |
| 4,148,950 bytes | 14,620 bytes | 46.6 ms |

Both kept the first line, the last line, and two explicit markers: `[output capture: 4148950 bytes
produced, kept the first 65536 and the last 1048576]` and `[21192 of 21476 lines omitted; rerun with a
filter such as grep or tail to see more]`. That is `bash.rs:36-44` - `MAX_CAPTURE_BYTES` 10 MB,
`CAPTURE_HEAD_BYTES` 64 KiB, `CAPTURE_TAIL_BYTES` 1 MiB - with a job log opened at `:154`.

So the row's long-standing premise, that a 1 MB result arrives as 7,500 tokens of tail with everything
before it lost, is wrong for this build: it is about 3,650 tokens with both ends kept and the loss
counted. Repeated lines are collapsed by `clean_terminal_counted` (`bash.rs:795`), and the count it
returns reaches the model on both paths: the foreground result folds it into `stdoutTruncated`, and a
background job's `TaskOutput` folds it into `truncated` alongside the dropped byte count, so a collapsed
tail no longer reports `truncated: false`. Bash already implements the recommendation below at the
tool level. It needs no improvement and gets none. **The literal line in this document is for the tools with no capture of their own** - Grep,
Glob, WebFetch, Agent, Task, js - not for Bash.

The stored artifact is not Bash's full output either: it is the capture, at most 65,536 + 1,048,576
bytes plus markers. Any line claiming completeness is therefore false for Bash, and a line for a
capturing tool must say kept-of-produced rather than "full output saved".

## What the preview must contain, per tool

One rule would be wrong for half the tools, because what a tool's output means differs.

- **Bash, js**: the end, because a command's verdict is there, and the beginning, because a failure is
  often the first thing printed. Two windows with an explicit elision marker between them, not one.
- **Grep**: the beginning. The total match count is carried in the line under the body (see below), not
  only in the preview, so a prefix cannot pass for a complete answer even when the body is cut short.
- **Glob**: the beginning, with the total path count carried the same way.
- **Agent, Task, WebFetch, TaskOutput, GetWorkflowRun**: the beginning. These are documents; the opening
  says what the thing is.

## The line the model reads instead of the body

Literal text, because the wording is the design. It must fit inside the tool's own budget - reserve the
space, never append past the cap. The envelope carries a 16 KiB preview with this line charged inside
it.

**The budget is counted in bytes; a Read offset is counted in lines.** Those are different units, and a
line that hands the model a byte count as an offset sends it to line 20,001 of a file that may hold four
hundred lines. The tool holds the text it emitted, so counting the newlines in the preview is exact and
free: emit the first line *not* shown, and the call is a line offset.

With a store, a head tool (Grep, Glob, WebFetch, Agent, Task):

```
[showed the first 20000 of 1048576 bytes (lines 1-412). Full output: .reev/tool-results/grep-0007.txt. Read the rest with Read {"file_path":".reev/tool-results/grep-0007.txt","offset":413}.]
```

With a store, a tail tool with no capture (js):

```
[showed the last 65536 of 1048576 bytes (lines 21488-21620). Full output: .reev/tool-results/js-0012.txt. Read the start with Read {"file_path":".reev/tool-results/js-0012.txt","limit":2000}.]
```

With a store, a capturing tool (Bash) - kept-of-produced, never "full output":

```
[showed the first 65536 and the last 1048576 of 4148950 bytes; the middle is not stored. Job log: .reev/tool-results/bash-0012.log. Read the start with Read {"file_path":".reev/tool-results/bash-0012.log","limit":2000}.]
```

Without a store, head:

```
[showed the first 20000 of 1048576 bytes; the remaining 1028576 were discarded. Re-run narrower: pipe through head/tail, or search for the line you need.]
```

Without a store, tail - the discarded part is the beginning, not "the rest":

```
[showed the last 65536 of 1048576 bytes; the first 983040 were discarded. Re-run narrower, e.g. `... 2>&1 | head -n 200`.]
```

For a count-shaped tool the total belongs in the line itself, not only in the preview body, because the
line is the one thing guaranteed to be read when the body is cut:

```
[showed 412 of 1180 matches (first 20000 of 1048576 bytes, lines 1-412). Full output: .reev/tool-results/grep-0007.txt. Read the rest with Read {"file_path":".reev/tool-results/grep-0007.txt","offset":413}.]
```

Four facts, every time: how much was shown, how much there was, which end was kept, and either a call
that gets the rest or the plain statement that the named part is gone.

## One vocabulary per result

When an envelope is emitted, the result carries no trim markers, no capture marker and no resultBudget
suffix. The envelope states the direction, the counts and the gap in one voice. When no envelope is
emitted, the trim's markers are the only vocabulary and the envelope is absent. Two markers describing
the same omission is how a model learns to ignore both.

## Where the store sits

One call site, after the scrub and before the trim:

1. scrub (`lib.rs:865`), unchanged
2. `serialize(tool_name, &scrubbed, &budget, &store, &capture)` - the store decision, the preview and
   the line, computed from the tool's own output on the **scrubbed** text, so no secret is written to
   disk and the count is not a trimmed remnant
3. scrub `o.meta` (`:870`), unchanged
4. the scrub notice (`:878-880`), unchanged

For artifact tools the trim at `:866` and `apply` at `:875` leave the path; they stay for non-artifact
tools. `apply` is not where the byte count comes from for these tools - for Bash it never fires at all,
and for Grep it is the second of two cuts.

## Constraints this requirement assumes, from the store decision

- The store writes inside the session roots, in a gitignored dot-directory, per session, with a hard
  per-session cap enforced on write and a sweep at session end. The paths above are placeholders of that
  shape; the real ones are the store's decision.
- The path must be readable by the same Read tool the model already has, so it must be inside the
  sandbox. A path outside it would be refused, and that refusal is correct.
- **A full budget means no write, never an eviction.** Deleting an artifact whose path the model already
  holds turns a working pointer into a dangling one, and the model cannot tell the difference. On a full
  session budget the envelope falls back to the no-store form and says so in its own voice.