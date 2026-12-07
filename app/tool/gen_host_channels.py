#!/usr/bin/env python3
"""Generate app/test/support/host_channels.dart from the host source.

The params rule belongs to the host: a channel either routes its params through the argument-array
decoder (`args()`, services_backend.rs:10-21 / services_settings.rs:19-28) or reads them out of an
object (`p.get(...)` / `p.as_object()`). This reads that decision out of the Rust that implements it
and writes it down with the file and line it came from, so the test layer never hand-maintains a
table that can certify a wrong call site.

Usage: python3 app/tool/gen_host_channels.py <repo-root> <out.dart>

The citations carry line numbers, so the table goes stale whenever a cited file gains or loses
a line above them. Any change to backend/crates/reev-protocol/src/services/mod.rs moves the
zcode-session citation, and adding a channel to CLI_METHODS moves it by exactly one. Regenerate
app/test/support/host_channels.dart in the same commit as the Rust change; the drift test in
app/test/host_channel_table_test.dart fails until you do.
"""
import os
import re
import sys


def rust_files(root):
    """Every host .rs file, in an order that depends on the file set and nothing else."""
    found = []
    for dirpath, dirnames, names in os.walk(os.path.join(root, "backend", "crates")):
        dirnames.sort()
        if "/target/" in dirpath or dirpath.endswith("/tests") or "/tests/" in dirpath:
            continue
        for n in sorted(names):
            if n.endswith(".rs"):
                found.append(os.path.join(dirpath, n))
    return sorted(found)


def order_files(paths, order):
    """The read order, for the test that proves the output does not depend on it."""
    if order in ("", "sorted"):
        return list(paths)
    if order == "reverse":
        return list(reversed(paths))
    if order.startswith("shuffle:"):
        import random
        shuffled = list(paths)
        random.Random(int(order.split(":", 1)[1])).shuffle(shuffled)
        return shuffled
    sys.exit("unknown --order: %s" % order)


def strip_test_modules(src):
    """Blank out `#[cfg(test)]` items, keeping every line number where it was.

    A test module can declare a Service for a real channel name: engine_executor.rs's
    `mod hook_cmd_tests` declares "zcode-session" and "hooks". Those are doubles, not
    definitions, and they must not be able to shadow the production entry.
    """
    out = list(src)
    i = 0
    while True:
        m = re.search(r"#\[cfg\(test\)\]", src[i:])
        if not m:
            return "".join(out)
        start = i + m.start()
        brace = src.find("{", start)
        semi = src.find(";", start, brace if brace != -1 else len(src))
        if brace == -1 or semi != -1:  # e.g. `#[cfg(test)] use foo;`
            i = start + 1
            continue
        depth, j = 0, brace
        while j < len(src):
            if src[j] == "{":
                depth += 1
            elif src[j] == "}":
                depth -= 1
                if depth == 0:
                    break
            j += 1
        for k in range(start, min(j, len(out) - 1) + 1):
            if out[k] != "\n":
                out[k] = " "
        i = j + 1


def is_reachable(rel, sources):
    """A .rs file is compiled only if a module declares it.

    `mod <name>;` in a sibling, or in the parent directory's mod.rs / lib.rs /
    main.rs. reev-protocol/src/watcher.rs is a stale copy of
    services/watcher.rs that nothing declares, so it is not the source of the
    `file-watcher` channel even though it defines one.
    """
    base = os.path.basename(rel)[:-3]
    if base in ("lib", "main", "mod"):
        return True
    d = os.path.dirname(rel)
    declarers = [r for r in sources
                 if r != rel and os.path.dirname(r) == d]
    parent = os.path.dirname(d)
    declarers += [r for r in sources
                  if r != rel and os.path.dirname(r) == parent
                  and os.path.basename(r) in ("mod.rs", "lib.rs", "main.rs")]
    pat = re.compile(r"\bmod\s+%s\s*;" % re.escape(base))
    return any(pat.search(sources[r]) for r in declarers)


def citation_path(citation):
    return citation.split(" ")[0].split(":")[0]


def citation_line(citation):
    try:
        return int(citation.split(" ")[0].rsplit(":", 1)[1])
    except (IndexError, ValueError):
        return 0


def is_test_path(path):
    return ("/tests/" in path or path.endswith("_test.rs")
            or path.endswith("_tests.rs") or "/test_support/" in path)


def resolve(candidates, forced):
    """One entry per channel, whatever order the files were read in.

    A production path always beats a test path. Two production paths for one
    channel are a real collision: the entry is emitted as a CONFLICT marker
    naming both, and the drift test fails on it, rather than the generator
    picking whichever the walk reached first and looking green.
    """
    entries = dict(forced)
    for name in sorted(candidates):
        if name in entries:
            continue
        cands = candidates[name]
        prod = [c for c in cands if not is_test_path(citation_path(c[1]))]
        pool = sorted(prod or cands,
                      key=lambda c: (citation_path(c[1]), citation_line(c[1])))
        shape, citation = pool[0]
        paths = {citation_path(c[1]) for c in pool}
        if len(paths) > 1:
            entries[name] = (shape, "CONFLICT: " + " | ".join(sorted({c[1] for c in pool})))
        else:
            entries[name] = (shape, citation)
    return entries


def main():
    root, out_path = sys.argv[1], sys.argv[2]
    order = "sorted"
    for a in sys.argv[3:]:
        if a.startswith("--order="):
            order = a.split("=", 1)[1]
    raw = {}
    for path in order_files(rust_files(root), order):
        raw[os.path.relpath(path, root)] = open(path, encoding="utf-8").read()
    files = {rel: strip_test_modules(src) for rel, src in raw.items()
             if is_reachable(rel, raw)}
    candidates = {}
    forced = {}

    def put(name, shape, citation):
        candidates.setdefault(name, []).append((shape, citation))

    def resolve_name(block, src):
        m = re.search(r'fn channel\(&self\) -> &\'static str \{\s*(?:\n\s*)?"([^"]+)"', block)
        if m:
            return m.group(1), m.start()
        m = re.search(r"fn channel\(&self\) -> &'static str \{\s*(?:\n\s*)?((?:self\.)?[A-Za-z_][\w:]*)\s*\}?", block)
        if not m:
            return None, 0
        ident = m.group(1)
        if ident.startswith("self."):
            field = ident[5:]
            c = re.search(r'%s:\s*"([^"]+)"' % re.escape(field), src)
            return (c.group(1) if c else None), m.start()
        leaf = ident.split("::")[-1]
        c = re.search(r"const %s: &(?:'static )?str = \"([^\"]+)\"" % re.escape(leaf), src)
        if c:
            return c.group(1), m.start()
        mod = ident.split("::")[0] if "::" in ident else None
        if mod:
            alias = re.search(r"use [\w:]*?([A-Za-z_][\w]*)\s+as\s+%s\s*;" % re.escape(mod), src)
            if alias:
                mod = alias.group(1)
            for r, s in files.items():
                if r.endswith("/%s/mod.rs" % mod) or r.endswith("/%s.rs" % mod):
                    c = re.search("const %s: &(?:'static )?str = \"([^\"]+)\"" % re.escape(leaf), s)
                    if c:
                        return c.group(1), m.start()
        found = set()
        for r, s in files.items():
            c = re.search("const %s: &(?:'static )?str = \"([^\"]+)\"" % re.escape(leaf), s)
            if c:
                found.add(c.group(1))
        if len(found) == 1:
            return found.pop(), m.start()
        return None, m.start()

    for rel_path, src in files.items():
        for m in re.finditer(r'FnChannel::new\(\s*\n?\s*"([^"]+)"', src):
            line = src.count("\n", 0, m.start()) + 1
            put(m.group(1), "args",
                "%s:%d (FnChannel; decoder services_backend.rs:10-21, applied at :61)" % (rel_path, line))
        for m in re.finditer(r'impl (?:[\w:]+::)?Service for \w+', src):
            start = m.start()
            nxt = src.find("\nimpl ", start + 10)
            block = src[start: nxt if nxt != -1 else len(src)]
            name, off = resolve_name(block, src)
            if not name:
                continue
            line = src.count("\n", 0, start + off) + 1
            if "args(params)" in block or "&args(" in block:
                shape, why = "args", "routes through the args() decoder (services_settings.rs:19-28)"
            elif "as_object()" in block or "p.get(" in block or "params.get(" in block:
                shape, why = "object", "reads the object (p.get / as_object)"
            else:
                shape, why = "object", "no args() routing; reads the params object"
            put(name, shape, "%s:%d (%s)" % (rel_path, line, why))
    sset = "backend/crates/reev-protocol/src/services_settings.rs"
    if sset in files:
        src = files[sset]
        m = re.search(r"pub fn register_settings.*?for \(name, commands\) in \[(.*?)\] \{", src, re.S)
        if m:
            line = src.count("\n", 0, m.start()) + 1
            for name in re.findall(r'\("([^"]+)"', m.group(1)):
                forced[name] = ("args", "%s:%d (Channel::call applies args() at :63)" % (sset, line))
    for name in ("_subscribe", "_unsubscribe"):
        put(name, "object", "backend/crates/reev-protocol/src/hub.rs:2056 (ConnHandler reads the params object)")

    entries = resolve(candidates, forced)

    lines = [
        "// GENERATED by app/tool/gen_host_channels.py from the host source. Do not edit by hand.",
        "//",
        "// Every host channel, the params shape it accepts, and the Rust that decides it. The app's",
        "// call sites are checked against this table by test/host_channel_table_test.dart, which also",
        "// re-derives the table from backend/ when the checkout has it.",
        "",
        "/// How a channel reads its `params`.",
        "enum HostParamsShape {",
        '  /// A positional argument array: `[...]`, `null`, `{"args": [...]}` or an empty object.',
        "  args,",
        "  /// An options object, read with `p.get(...)` / `p.as_object()`.",
        "  object,",
        "}",
        "",
        "class HostChannel {",
        "  const HostChannel(this.shape, this.source);",
        "  final HostParamsShape shape;",
        "  final String source;",
        "}",
        "",
        "const hostChannels = <String, HostChannel>{",
    ]
    for name in sorted(entries):
        shape, cite = entries[name]
        lines.append("  '%s': HostChannel(HostParamsShape.%s, '%s')," % (name, shape, cite.replace("'", "\\'")))
    lines += ["};", ""]
    open(out_path, "w", encoding="utf-8").write("\n".join(lines))
    print("wrote %d channels to %s" % (len(entries), out_path))


if __name__ == "__main__":
    main()
