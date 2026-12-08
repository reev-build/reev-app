#!/usr/bin/env python3
"""Generate app/test/support/host_channels.dart from the host source.

The params rule belongs to the host: a channel either routes its params through the argument-array
decoder (`args()`) or reads them out of an object (`p.get(...)` / `p.as_object()`). This reads that
decision out of the Rust that implements it and writes it down with the code it came from, so the
test layer never hand-maintains a table that can certify a wrong call site.

A citation is an anchor, not a line number: the file, the enclosing item, and the normalised text
of the line that decides the shape.

    backend/crates/reev-android/src/lib.rs in fn build_registry :: FnChannel::new("access",

An anchor moves with the code it names. A file that gains or loses lines above a cited site
produces the same table, byte for byte, so a lane that only shifts lines does not have to run this
generator. A change to the deciding code itself does change the table: the anchor is re-derived
from the new text, the drift test in app/test/host_channel_table_test.dart sees a different table,
and the entry that changed is the channel whose shape may have moved.

Every anchor is resolved against the source as it is written and has to match exactly one place
inside its item. Zero matches (the item is gone, or the text moved out of it) or several (the text
is duplicated, so the citation could be read as either one) is a loud failure here rather than a
table that reads as if it had been checked. `--verify` runs the same resolution over a committed
table, which is how the dart test re-checks a citation without a line number to trust.

Usage: python3 app/tool/gen_host_channels.py <repo-root> <out.dart>
       python3 app/tool/gen_host_channels.py <repo-root> <table.dart> --verify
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
    return citation.split(" ", 1)[0]


def is_test_path(path):
    return ("/tests/" in path or path.endswith("_test.rs")
            or path.endswith("_tests.rs") or "/test_support/" in path)


# --- anchors ------------------------------------------------------------------------------------
#
# A citation is `path in <item> :: <normalised text of the deciding line>`. Nothing in it is a
# line number, so nothing in it moves when a line above it moves.

ITEM_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?"
    r"(?:extern\s+\"[^\"]*\"\s+)?(fn|impl|mod|trait|struct|enum|union)\b")
CITE_RE = re.compile(r"^(?P<path>\S+) in (?P<item>.*?) :: (?P<text>.*)$", re.S)
ENTRY_RE = re.compile(
    r"^  '((?:[^'\\]|\\.)*)': HostChannel\(HostParamsShape\.(\w+), '((?:[^'\\]|\\.)*)'\),$")


def norm(text):
    """The one normalisation both sides of a citation use: whitespace only, never content.

    Line breaks, indentation and a reflowed argument list all collapse to the same string, which is
    what makes an anchor survive a move. Anything that changes a token changes the anchor.
    """
    t = re.sub(r"\s+", " ", text).strip()
    t = re.sub(r"([\(\[])\s+", r"\1", t)
    t = re.sub(r"\s+([\)\]])", r"\1", t)
    return t


def mask(src):
    """Blank out string and char literals and comments, keeping every offset and newline.

    Structure is then readable without a lexer: a `{` inside a string is not a block, and a `fn`
    inside a comment is not an item. Only structure is read from this; citations are cut out of
    the raw text, because a channel name lives in a string literal.
    """
    out = list(src)
    n = len(src)
    i = 0

    def blank(a, b):
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j == -1 else j
            blank(i, j)
            i = j
        elif c == "/" and src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif src.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif c == "r" and (src.startswith('r"', i) or src.startswith("r#", i)):
            m = re.match(r'r(#*)"', src[i:])
            if not m:
                i += 1
                continue
            close = '"' + m.group(1)
            j = src.find(close, i + m.end())
            j = n if j == -1 else j + len(close)
            blank(i, j)
            i = j
        elif c == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == '"':
                    j += 1
                    break
                j += 1
            blank(i, j)
            i = j
        elif c == "'":
            m = re.match(r"'(?:\\.[^']{0,8}|[^'\\])'", src[i:])
            if m:  # a char literal; otherwise this is a lifetime like 'static
                blank(i, i + m.end())
                i += m.end()
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


class Source:
    """One Rust file, indexed by structure: brace depth, brace pairs, and item spans."""

    def __init__(self, raw):
        self.raw = raw
        self.masked = mask(raw)
        self.line_starts = [0]
        for i, c in enumerate(raw):
            if c == "\n":
                self.line_starts.append(i + 1)
        self.depth = []
        d = 0
        for line in self.masked.split("\n"):
            self.depth.append(d)
            d += line.count("{") - line.count("}")
        self.pairs = {}
        stack = []
        for i, c in enumerate(self.masked):
            if c == "{":
                stack.append(i)
            elif c == "}" and stack:
                self.pairs[stack.pop()] = i
        self.items = self._items()

    def line_of(self, pos):
        lo, hi = 0, len(self.line_starts) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if self.line_starts[mid] <= pos:
                lo = mid
            else:
                hi = mid - 1
        return lo

    def line_span(self, pos):
        """The whole line around `pos`, as (start, end) offsets."""
        line = self.line_of(pos)
        start = self.line_starts[line]
        end = self.line_starts[line + 1] - 1 if line + 1 < len(self.line_starts) else len(self.raw)
        return start, end

    def _items(self):
        items = []
        for line, text in enumerate(self.masked.split("\n")):
            m = ITEM_RE.match(text)
            if not m:
                continue
            start = self.line_starts[line]
            header = norm(self.raw[start:self.line_starts[line + 1] - 1
                                   if line + 1 < len(self.line_starts) else len(self.raw)])
            if header.endswith("{"):
                header = header[:-1].rstrip()
            if m.group(1) == "fn":  # the symbol is the name, not the argument list
                header = re.sub(r"^(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?"
                                r"(?:unsafe\s+)?(?:extern\s+\"[^\"]*\"\s+)?fn\s+(\w+).*$",
                                r"fn \1", header)
            brace = self.masked.find("{", start)
            end = len(self.raw)
            if brace != -1 and brace in self.pairs and self.line_of(brace) - line <= 2:
                end = self.pairs[brace] + 1
            items.append({"line": line, "depth": self.depth[line], "kind": m.group(1),
                          "header": header, "start": start, "end": end})
        return items

    def item_span(self, header):
        """The one item whose header normalises to `header`; zero or several is a failure."""
        found = [it for it in self.items if it["header"] == header]
        return found

    def enclosing(self, pos):
        """The item a position lives in: the innermost `impl` if there is one, else the innermost item.

        The impl is preferred because it is what names the channel (`impl Service for Foo`); an fn
        header alone is not unique in a file that holds twenty of them.
        """
        holds = [it for it in self.items if it["start"] <= pos < it["end"]]
        impls = [it for it in holds if it["kind"] == "impl"]
        if impls:
            return impls[-1]
        return holds[-1] if holds else None

    def count_in(self, span, text):
        start, end = span
        return norm(self.raw[start:end]).count(text)


def anchor(src, rel_path, start, end, exact=False):
    """Cite `src[start:end]` by the item it lives in and its normalised text."""
    item = src.enclosing(start)
    if item is None:
        return None
    if exact:
        text = norm(src.raw[start:end])
        if src.count_in((item["start"], item["end"]), text) != 1:
            sys.exit("gen_host_channels.py: %r in %r does not name one place" % (text, item["header"]))
    else:
        text = deciding_text(src, item, start)
    return "%s in %s :: %s" % (rel_path, item["header"], text)


def deciding_text(src, item, start):
    """The deciding text: the line itself, widened to its block only when the line names two places.

    `let o = p.as_object().ok_or("params")?;` is the deciding line of four different commands in
    onboarding_record.rs, and the five params reads of mcp_apps_svc.rs are the same line five
    times. Citing either of those as-is would name a place that is not one place, so the anchor
    grows upward to the enclosing block (`"readResource" => {`), which is the smallest span that
    does name one. Widening never reaches past the item: text that is still duplicated inside its
    own impl is a failure, not something to paper over with a line number.
    """
    span = (item["start"], item["end"])
    line_start, line_end = src.line_span(start)
    text = norm(src.raw[line_start:line_end])
    if src.count_in(span, text) == 1:
        return text
    opens = [i for i, ln in enumerate(src.masked.split("\n"))
             if ln.rstrip().endswith("{") and src.line_starts[i] < line_start
             and src.line_starts[i] >= item["start"]]
    for line in reversed(opens):
        text = norm(src.raw[src.line_starts[line]:line_end])
        if src.count_in(span, text) == 1:
            return text
    sys.exit("gen_host_channels.py: the deciding line in %r matches more than one place even "
             "with its enclosing blocks, so it cannot be cited: %s" % (item["header"], text))


def resolve_citation(source, citation):
    """Re-resolve a citation against a file: exactly one item, exactly one place inside it.

    Returns (ok, why). The item header has to name one item in the file, and the text has to occur
    once inside that item - not once in the file, because a header like `fn call(&self, ...)`
    legitimately appears in every impl a file holds.
    """
    m = CITE_RE.match(citation)
    if not m:
        return False, "not a `path in <item> :: <text>` anchor"
    item, text = m.group("item"), m.group("text")
    spans = source.item_span(item)
    if not spans:
        return False, "no item normalises to %r in this file" % item
    if len(spans) > 1:
        return False, "%d items normalise to %r, so the item alone does not say which one" % (
            len(spans), item)
    n = source.count_in((spans[0]["start"], spans[0]["end"]), text)
    if n == 0:
        return False, "that text is not in %r any more" % item
    if n > 1:
        return False, "that text appears %d times in %r, so it does not name one place" % (n, item)
    return True, ""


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
        pool = sorted(prod or cands, key=lambda c: (citation_path(c[1]), c[1]))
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
    verify = "--verify" in sys.argv[3:]
    for a in sys.argv[3:]:
        if a.startswith("--order="):
            order = a.split("=", 1)[1]
    raw = {}
    for path in order_files(rust_files(root), order):
        raw[os.path.relpath(path, root)] = open(path, encoding="utf-8").read()
    files = {rel: strip_test_modules(src) for rel, src in raw.items()
             if is_reachable(rel, raw)}
    sources = {}

    def source(rel):
        if rel not in sources:
            sources[rel] = Source(files[rel])
        return sources[rel]

    if verify:
        return verify_table(out_path, source)

    candidates = {}
    forced = {}

    def put(name, shape, rel_path, start, end, exact=False):
        cite = anchor(source(rel_path), rel_path, start, end, exact)
        if cite is None:
            sys.exit("gen_host_channels.py: %s: no enclosing item in %s, so it cannot be cited"
                     % (name, rel_path))
        candidates.setdefault(name, []).append((shape, cite))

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
        # A channel registered through `FnChannel::new(...)`: the constructor is the decision, so
        # the citation is the constructor call through the channel name it registers.
        for m in re.finditer(r'FnChannel::new\(\s*\n?\s*"([^"]+)"', src):
            open_quote = src.find('"', m.start())
            end = src.find('"', open_quote + 1) + 1
            if src[end:end + 1] == ",":
                end += 1
            put(m.group(1), "args", rel_path, m.start(), end, exact=True)
        for m in re.finditer(r'impl (?:[\w:]+::)?Service for \w+', src):
            start = m.start()
            nxt = src.find("\nimpl ", start + 10)
            block = src[start: nxt if nxt != -1 else len(src)]
            name, _ = resolve_name(block, src)
            if not name:
                continue
            if "args(params)" in block or "&args(" in block:
                shape, pats = "args", (r"args\(params\)", r"&args\(")
            elif "as_object()" in block or "p.get(" in block or "params.get(" in block:
                shape, pats = "object", (r"as_object\(\)", r"p\.get\(", r"params\.get\(")
            else:
                # Nothing reads or routes the params object: the shape is decided by the absence,
                # so the citation is the `call` that would have to grow an args() to change it.
                shape, pats = "object", (r"fn call\(",)
            hits = [start + re.search(p, block).start() for p in pats if re.search(p, block)]
            if not hits:
                sys.exit("gen_host_channels.py: %s declares channel %r and nothing in it decides "
                         "the params shape, so there is nothing to cite" % (rel_path, name))
            put(name, shape, rel_path, *source(rel_path).line_span(min(hits)))
    sset = "backend/crates/reev-protocol/src/services_settings.rs"
    if sset in files:
        src = files[sset]
        m = re.search(r"pub fn register_settings.*?for \(name, commands\) in \[(.*?)\] \{", src, re.S)
        if m:
            span = source(sset).line_span(m.start())
            for name in re.findall(r'\("([^"]+)"', m.group(1)):
                cite = anchor(source(sset), sset, *span)
                forced[name] = ("args", cite)
    hub = "backend/crates/reev-protocol/src/hub.rs"
    if hub in files:
        m = re.search(r'm == "host/_subscribe"', files[hub])
        if not m:
            sys.exit("gen_host_channels.py: %s no longer routes host/_subscribe, so the "
                     "_subscribe entries cannot be cited" % hub)
        span = source(hub).line_span(m.start())
        for name in ("_subscribe", "_unsubscribe"):
            put(name, "object", hub, *span)

    entries = resolve(candidates, forced)

    bad = []
    for name in sorted(entries):
        shape, cite = entries[name]
        if cite.startswith("CONFLICT"):
            continue
        ok, why = resolve_citation(source(citation_path(cite)), cite)
        if not ok:
            bad.append("%s: %s -> %s" % (name, cite, why))
    if bad:
        sys.exit("gen_host_channels.py: %d citation(s) do not resolve to exactly one place:\n  %s"
                 % (len(bad), "\n  ".join(bad)))

    lines = [
        "// GENERATED by app/tool/gen_host_channels.py from the host source. Do not edit by hand.",
        "//",
        "// Every host channel, the params shape it accepts, and the Rust that decides it. The app's",
        "// call sites are checked against this table by test/host_channel_table_test.dart, which also",
        "// re-derives the table from backend/ when the checkout has it.",
        "//",
        "// A citation is `path in <item> :: <normalised text of the deciding line>` - an anchor, not a",
        "// line number, so it survives anything that moves above it. `FnChannel::new(\"name\"` means",
        "// the channel goes through the args() decoder (services_backend.rs, FnChannel::call); a",
        "// Service impl is cited at the line that routes through args() or reads the params object.",
        "// The generator resolves every anchor to exactly one place in its item, and",
        "// `gen_host_channels.py --verify` re-resolves a committed table the same way.",
        "//",
        "// The anchor names the smallest span that resolves to one place: the deciding line, or - when",
        "// that line is duplicated inside the impl, as onboarding_record's four commands and",
        "// mcp_apps_svc's five params reads are - the enclosing block that holds it. A change to the",
        "// deciding line inside that span changes the table and reddens the drift test; a change",
        "// elsewhere in the same impl does not. A channel whose shape is decided by the absence of",
        "// args() routing - it forwards the params object instead of decoding it - is cited at the",
        "// `fn call` that would have to change for the shape to change.",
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
        lines.append("  '%s': HostChannel(HostParamsShape.%s, '%s')," % (name, shape, dart_escape(cite)))
    lines += ["};", ""]
    open(out_path, "w", encoding="utf-8").write("\n".join(lines))
    print("wrote %d channels to %s" % (len(entries), out_path))


def dart_escape(text):
    return text.replace("\\", "\\\\").replace("'", "\\'").replace("$", "\\$")


def dart_unescape(text):
    out, i = [], 0
    while i < len(text):
        c = text[i]
        if c == "\\" and i + 1 < len(text):
            out.append({"n": "\n", "t": "\t", "r": "\r"}.get(text[i + 1], text[i + 1]))
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def verify_table(table_path, source):
    """Re-resolve every citation a committed table carries, and fail loudly on any that drifted."""
    bad = []
    seen = 0
    for line in open(table_path, encoding="utf-8").read().split("\n"):
        m = ENTRY_RE.match(line)
        if not m:
            continue
        name, _shape, cite = m.group(1), m.group(2), dart_unescape(m.group(3))
        if cite.startswith("CONFLICT"):
            continue
        seen += 1
        rel = citation_path(cite)
        try:
            src = source(rel)
        except KeyError:
            bad.append("%s: %s -> no such file in this checkout" % (name, cite))
            continue
        ok, why = resolve_citation(src, cite)
        if not ok:
            bad.append("%s: %s -> %s" % (name, cite, why))
    if bad:
        sys.exit("gen_host_channels.py --verify: %d of %d citation(s) no longer resolve to exactly "
                 "one place:\n  %s\nRegenerate with: python3 app/tool/gen_host_channels.py . "
                 "app/test/support/host_channels.dart" % (len(bad), seen, "\n  ".join(bad)))
    print("verified %d citation(s) in %s" % (seen, table_path))


if __name__ == "__main__":
    main()
