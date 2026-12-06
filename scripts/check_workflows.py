#!/usr/bin/env python3
"""Refuse to push a workflow file GitHub will not load.

A duplicate key in a workflow is not a warning to GitHub, it rejects the whole
file. The run it creates then has zero jobs, conclusion "failure", and the run
is named after the file path (`.github/workflows/linux-gates.yml`) instead of
the workflow's own `name:`. There is no error line anywhere in it, so the
signature reads as "the gate failed" when the truth is "the file did not
parse" - and every job behind it, including the ones that would have caught the
mistake, silently never runs.

That happened on 2026-12-06: fb5c0a19 added `if: always()` to ten steps and put
it on one step twice. Two pushes went out with the gate dead. This check lives
here, in the only path that pushes, rather than in a habit: a check that depends
on someone remembering dies with their attention.

Usage:
    scripts/check_workflows.py [rev]        default rev: HEAD

Reads the workflows as committed at that rev, not from the working tree: what
gets pushed is the commit, so an uncommitted edit must not be able to hide a bad
committed file or block a good push.

Exit 0 when every workflow parses and has jobs. Exit 1 with one line per problem
otherwise. Exit 2 when it cannot check at all (no python yaml), because a gate
that cannot check must not wave the push through.
"""

import subprocess
import sys

SIGNATURE = (
    "If a pushed workflow shows total_count 0 jobs, conclusion failure, and a run\n"
    "named after the file path instead of the workflow name, the file did not\n"
    "parse. It did not fail.\n"
    "The fix, in each case above: delete the key named as the duplicate (the later\n"
    "line), keep the earlier one, commit that deletion, and push again. Do not\n"
    "add anything else in the same commit - a parse fix is one deletion."
)


class StrictLoader(object):
    pass


def load_strict(text, path):
    """Parse YAML rejecting duplicate keys. Returns (data, error)."""
    try:
        import yaml
    except ImportError:
        return None, "PyYAML is not installed, so no workflow can be checked"
    import yaml

    class Loader(yaml.SafeLoader):
        pass

    def mapping(loader, node, deep=False):
        seen = {}
        for key_node, value_node in node.value:
            key = loader.construct_object(key_node, deep=deep)
            if key in seen:
                raise ValueError(
                    "duplicate key %r at line %d (first at line %d): "
                    "DELETE the %r at line %d, keep the one at line %d"
                    % (
                        key,
                        key_node.start_mark.line + 1,
                        seen[key],
                        key,
                        key_node.start_mark.line + 1,
                        seen[key],
                    )
                )
            seen[key] = key_node.start_mark.line + 1
        return loader.construct_mapping(node, deep=deep)

    Loader.add_constructor(
        yaml.resolver.BaseResolver.DEFAULT_MAPPING_TAG, mapping
    )
    try:
        return yaml.load(text, Loader=Loader), None
    except yaml.YAMLError as exc:
        return None, str(exc).replace("\n", " ")
    except ValueError as exc:
        return None, str(exc)


def workflows_at(rev):
    out = subprocess.run(
        ["git", "ls-tree", "-r", "--name-only", rev, ".github/workflows"],
        capture_output=True,
        text=True,
    )
    if out.returncode != 0:
        raise SystemExit("check_workflows: cannot list workflows at %s: %s" % (rev, out.stderr.strip()))
    paths = [
        p
        for p in out.stdout.splitlines()
        if p.endswith(".yml") or p.endswith(".yaml")
    ]
    files = []
    for path in sorted(paths):
        body = subprocess.run(
            ["git", "show", "%s:%s" % (rev, path)], capture_output=True, text=True
        )
        if body.returncode != 0:
            raise SystemExit("check_workflows: cannot read %s at %s" % (path, rev))
        files.append((path, body.stdout))
    return files


def main(argv):
    rev = argv[1] if len(argv) > 1 else "HEAD"
    files = workflows_at(rev)
    if not files:
        print("check_workflows: no workflows found at %s" % rev)
        return 2

    problems = []
    for path, text in files:
        data, error = load_strict(text, path)
        if error:
            problems.append("%s: %s" % (path, error))
            continue
        if not isinstance(data, dict):
            problems.append("%s: not a mapping at the top level" % path)
            continue
        if not isinstance(data.get("jobs"), dict) or not data["jobs"]:
            problems.append("%s: no jobs" % path)
            continue
        for name, job in data["jobs"].items():
            if not isinstance(job, dict):
                problems.append("%s: job %r is not a mapping" % (path, name))
            elif "uses" not in job and "runs-on" not in job:
                problems.append("%s: job %r has neither runs-on nor uses" % (path, name))

    if problems:
        print("check_workflows: %d workflow file(s) at %s would be rejected by GitHub:" % (len(problems), rev), file=sys.stderr)
        for problem in problems:
            print("  " + problem, file=sys.stderr)
        print(SIGNATURE, file=sys.stderr)
        return 1

    print("check_workflows: %d workflow(s) at %s parse clean" % (len(files), rev))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
