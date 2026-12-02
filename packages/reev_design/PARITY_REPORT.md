# Parity report: kit fixtures vs original shots

Harness: `python3 tool/parity_diff.py [--tol 24] [--max-pct 2]` pairs ref/shots/*__dark__ltr__1.0__390x844.png (780x1688, downscaled to 390x844) with test/goldens/parity_*_ltr.png. Writes shot|golden|diff images and report.md. The library holds 3 shots only; all 3 are covered. Raw diff % stays above the 2% PASS line on purpose: the deltas below are intentional or shell artwork.

| shot | diff % | status |
|---|---|---|
| home-empty | 6.3 (was 11.2 before fixture + fixes) | REVIEW, all remaining deltas intentional |
| mode-menu | 7.7 | REVIEW, intentional |
| add-context-menu | 17.3 | REVIEW, intentional (suggestion list design) |

## Fixed (bugs)
| Delta | Fix |
|---|---|
| Quick chips were full pills; original is a rounded rectangle | `ReevButton(shape: ReevButtonShape.rounded)` (md radius), default pill unchanged |
| Project selector sat outside the composer; original has it as a header inside the card | `ReevComposer(header:)` slot |
| Banner (Set + dismiss) was loose glass buttons; original is a bordered bar | fixture now a bordered bar with ghost rounded Set |
| Mode menu: icon leading, selected only by check | icon leading, trailing check (earlier round) |
| Mode menu opened downward over the chips; original opens upward from the composer | `ReevSelectMenu` offsets upward (Flutter clamps on screen) |
| Mode menu selected row bold 700 | 500, check carries selection |
| Mode menu min width 200 vs original ~255 | minWidth 256 |

## Intentional deltas
| Delta | Reason |
|---|---|
| Greeting 16px bold vs 20px regular, composer text 16px vs 14px, caption sizes | readable phone sizes, token-bound (tokens untouched), A11y rules |
| Send button 44dp target with 36 visual, toolbar icons 44dp | 44dp touch rule |
| Header buttons plain icons vs bordered circles | shell chrome, not kit scope |
| REEV gradient wordmark | shell artwork |
| Mode control shows icon + label + chevron | visible label for a11y, original is icon only |
| Suggestion list: floating glass strips, brand ring on selected, no outer card | kit design decision (44dp rows, glass over any background) |
| Suggestion list: file-type icons and footer hints | now supported by `ReevSuggestion.leading` and `ReevComposer.footerHints/footerNote`; shell supplies icons and strings |
| Divider after the first mode option | now `ReevOption.dividerBefore` |
| Disabled send looks muted | same as original |
