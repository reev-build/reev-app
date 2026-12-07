---
name: python
description: Python engineering discipline — environment and dependency management (venv, never global pip), project layout, typing, packaging, and common runtime traps. Use when writing or debugging Python code, setting up a Python project, or installing Python dependencies.
---

# Python

## Environment first (never install globally)

```bash
python3 -m venv .venv && . .venv/bin/activate
pip install -r requirements.txt   # or: uv pip install (much faster)
```

- Never `pip install` into the system/user site-packages, never `sudo pip`.
- On shared/restricted environments (termux, app sandbox): create the venv **inside the project folder**; third-party deps live with the project.
- Pin with a lock file (requirements.txt / uv.lock / pyproject + lock). Record the Python version (`python3 --version`) alongside.

## Project layout

```
project/
  pyproject.toml      # metadata + deps (even for scripts)
  src/<package>/      # importable code
  tests/              # pytest
  scripts/            # one-off utilities
```

- Prefer `src/` layout — it prevents accidentally importing the repo folder instead of the installed package.
- Type hints on public functions; `mypy`/`pyright` clean where the project already checks. Types are documentation that executes.

## Runtime traps (the usual bugs)

- Mutable default arguments (`def f(x=[])`) — shared across calls. Use `None` + create inside.
- Late-binding closures in loops (lambdas capturing the loop variable) — bind via default arg or factory.
- Dict/set iteration while mutating → RuntimeError; iterate over a copy.
- `is` vs `==`: `is` only for singletons (None/True). Small-int caching makes `is` look correct then fail.
- Floating point: money/decimals use `decimal.Decimal`, not float.
- Async: never block the loop (`time.sleep`, heavy CPU) — `asyncio.sleep`, executors, or threads.
- GIL: threads help I/O-bound only; CPU-bound uses processes (`multiprocessing`) or native code.

## Verification

- `pytest` for tests; one test per non-trivial behavior change.
- Before shipping a script: run it once on the real input path; `python -m py_compile` is not a test.
- Lint with `ruff` (format + lint) when available.

## Packaging

- Distribute via `pyproject.toml` (PEP 621); console entry points over `if __name__` scripts for anything shared.
- Prefer stdlib (`pathlib`, `dataclasses`, `argparse`, `sqlite3`, `http.server`, `unittest`) over a dependency for small jobs — stdlib first, always.
