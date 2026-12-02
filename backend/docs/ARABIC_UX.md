# Arabic-first UX rules

Owner: extensions lane (this doc). The engine lane owns the eval harness that checks these rules.
Source: consolidated from the Arabic-first UX research report (2026-12-02) and the RTL/session-pane audit deltas.
Status: rules are agreed; per-item implementation lives with the named lane.

## 1. Text direction and bidi

- Base direction is per message/paragraph, decided by the first strong character (UAX #9), not by the app locale. An Arabic prompt renders RTL; an English line in the same thread renders LTR.
- The LtrIsland pattern for mixed numbers and tokens: neutral characters (? : . ! @ - parentheses) get misplaced between mixed-direction runs, so inline code, URLs, file paths and identifiers inside Arabic prose are wrapped in Unicode bidi isolates (LRI/FSI + PDI) or dedicated spans. In the design package this is `BidiText` with `isolateLtrTokens` applied only inside RTL paragraphs, with `TextAlign.start`, code runs skipped (matches the original web UI's skip-code rule), and direction markers stripped from accessibility semantics labels.
- Code blocks, diffs, terminal output and file paths are always LTR and left-aligned inside the RTL layout, with their own horizontal scroll; line numbers LTR.
- App chrome mirrors fully in RTL: back arrows, swipe-to-rewind direction, approve/deny button order. Icons that imply direction are mirrored; media/play icons are not.
- Caret and selection on mixed strings are a known Flutter weak spot: golden/integration tests must cover mixed strings (Arabic sentence + `git commit -m "fix"` + digits) in both ambient directions.

## 2. Arabic copy and language policy

- The user writes Arabic; the answer is in the user's language. Code, identifiers, commands and paths stay in English/LTR inside the Arabic reply.
- System prompt, tool descriptions and tool outputs stay in English: they dominate token count, are cache-stable, and keep tool output searchable. Never translate paths or commands. Tooling must preserve UTF-8 and Arabic filenames; git/diff output stays LTR.
- Compaction and summaries are written in the session language, with code references verbatim.
- User input is normalized before sending (never altering the stored original): strip tatweel and optional diacritics, Unicode NFKC, and convert Arabic-Indic digits to ASCII only inside code/commands/paths, never in prose.
- Optional "answer briefly" default for Arabic sessions to offset output token cost. Optional cheap-model translation of long Arabic specs to English only if the user opts in.

## 3. Numerals in context

- User-facing numbers follow the user's locale preference (Arabic-Indic vs Western), default Western for Egypt since technical content uses Western digits.
- Never convert digits inside code, versions, line numbers, token counts or timestamps; timestamps use a fixed LTR slot (e.g. "05:15 PM" stays LTR inside an RTL header).
- Arabic-Indic digits typed by the user are accepted in prompts and numeric fields and normalized to ASCII on parse only.

## 4. Touch targets and accessibility

- Minimum touch target is 48dp (use `minHeight: 48`, never a fixed 48px box); titles wrap to two lines instead of clipping and are marked as headers for screen readers.
- Traversal order must follow reading direction (RTL rows visit right to left); layouts that rely on Flutter's geometry sort (reversed ListView, floating headers in a Stack) get an explicit `OrdinalSortKey` fallback when the order is wrong.
- Every section gets a semantics header node (settings sections, file explorer, diff file/hunk headings, per-turn headers).

## 5. Tokens and cost (engine/models)

- Arabic prompts cost more tokens than the same English meaning. Measured ratios (third-party router vendor, broadrouter.com/blog/tokens-per-word-arabic-english, dataset v4 2026-11-15, indicative): MSA 1.31x (Qwen3.8 27B) to 1.77x (GLM 5.3); GPT o200k 1.38x; Gulf dialect samples lower (1.21-1.57x). No measured Claude/Gemini numbers: unverified.
- Measure a per-model "Arabic token factor" at runtime (prompt_tokens of a fixed Arabic probe vs an English probe, once per model, cached) and feed it to the context meter and cost view.

## 6. Voice input (Egyptian Arabic)

- Default: Android SpeechRecognizer / Google dictation with the ar-EG locale and a mixed-language hint; always show the transcript for editing before send (code words like "git"/"npm" are likely transcription errors; keep Latin transliteration for code terms).
- Later: opt-in on-device/cloud Whisper after an eval (Egyptian fine-tunes exist on Hugging Face; licenses and accuracy unverified). The hub receives transcript text only; audio goes to a provider only if the user chooses that provider.

## 7. Eval (engine lane owns the harness)

- Arabic variant of 10 REEV-Smoke tasks (Arabic prompt, English repo): measure resolve rate and token cost vs English.
- Arabic voice test set: 50 Egyptian prompts mixing code terms; measure word error rate.
- Golden tests for the bidi rules at the agreed viewports (390/412/430), including `mixed_bidi_ltr.png` / `mixed_bidi_rtl.png`, shipped inside the packages they test (no loose `test/failures/` directories).
