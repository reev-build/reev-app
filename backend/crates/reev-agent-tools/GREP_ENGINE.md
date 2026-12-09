# Why Grep is in-process, and what "ripgrep-compatible" means here

**Decision.** Grep searches with the `regex` crate over an `ignore` walker, in this process. It does not
spawn ripgrep and no `rg` binary is vendored anywhere in this repository.

**Why it had to be this way.** The reference spawns a real ripgrep: `searchText` tries
`searchTextWithRipgrep` and falls back to a JavaScript implementation only when the rg runtime itself
fails (`apps/zcode-cli/packages/adapters/src/fs/index.ts:464-482`), with an explicit argument plan at
`:925-976` and per-platform ripgrep 14.1.1 binaries pinned by sha256
(`third-party/native-search/sources.json`, materialized under
`apps/zcode-cli/dependencies/native-search/`). It can do that because it has a native-binary channel.
This port has none, so an in-process engine was the only choice that keeps Grep working on every target
it ships to. This is a structural decision, not an accident, and it was previously recorded nowhere but
one header line - which is why it read as an accident for three days.

**The numbers, same input, same machine, release profile, rg 14.1.1 (the version the reference pins):**

| input | ours | rg |
| --- | --- | --- |
| 2,000 files, files_with_matches | 1,019 us median, 72,784 B peak alloc | 5.4 ms wall, 9,860 KB peak RSS |
| 2,000 files, count | 1,416 us | 6.5 ms |
| 30,000 files, files_with_matches | 1,651 us median, 269,802 B peak | 75.9 ms, 9,892 KB |

Caveat, and it belongs wherever these numbers are quoted: ours is measured in-process with warm caches
and rg as a process end to end, so the margin is flattered at the edges. It is not flattered by 46x. There
is no speed win to take here; spawning rg would make Grep slower and about 130x heavier in memory.

**What "ripgrep-compatible" was traded away, deliberately:**

- *Long lines.* rg is told `--max-columns 500` and prints `[Omitted long matching line]` when a match
  sits beyond it. Ours clips the line at 2,000 characters and shows the match. A model that asked for a
  match is better served by a clipped one than by a refusal to say what it was.
- *File selection.* rg gets explicit `--hidden` plus `--glob !<dir>` and `--glob !**/<dir>/**` for
  `.git`, `.svn`, `.hg`, `.bzr`, `.jj`, `.sl` (`index.ts:944-946`). Ours gets the same result from the
  walker's VCS and ignore defaults. Verified on a ten-file fixture: both find hidden files, both skip
  gitignored files, both skip `.git`, neither matches a binary file, both agree per file in count mode.

**How a differential is run here, and the mistake that produced this paragraph.** A comparison is only a
comparison if both sides get the same inputs. The first pass at the `.git` case ran rg without the
reference's exclusion globs, saw `.git/config.rs` come back, and read it as the reference's behaviour -
which would have put "the port is safer than the thing it ports" into this file on the strength of an
omitted argument. The reference's argument list has to be assembled in one place and handed to both
sides, never retyped at a prompt.
