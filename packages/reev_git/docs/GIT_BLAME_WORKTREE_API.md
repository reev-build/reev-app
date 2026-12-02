# Blame and worktree: backend contract (proposed, v1)

The git-conflict delta (f7993443) contains NONE of these commands. The UI is
built against the Dart interfaces `GitBlameService` and `GitWorktreeService`.
Backend must add them to the git channel.

## blame
`blame {workspacePath, path, rev?}` -> `[{line, hash, author, text, authoredAtMs?, summary, boundary}]`
- Run `git blame --porcelain [rev] -- path`. One entry per line, 1-based.
- Uncommitted lines have an all-zero hash. The UI shows "Not committed yet".
- The UI cuts at 5000 lines and says so.

## worktrees
- `listWorktrees {workspacePath}` -> `[{path, head, branch?, isMain, isCurrent, locked, prunable}]` from `git worktree list --porcelain`. `branch` is the short name, null when detached.
- `addWorktree {workspacePath, path, branch, createBranch}`: `git worktree add [-b branch] path [branch]`.
- `removeWorktree {workspacePath, path, force=false}`: never force by default. Git refuses on uncommitted changes; return the git message as the error.
- Errors: reuse `branch-in-other-worktree`. The UI shows the message as is.
- The UI suggests the path `<main-parent>/<repo>-<branch-slug>` and calls `onOpen(path)` to switch the workspace.
