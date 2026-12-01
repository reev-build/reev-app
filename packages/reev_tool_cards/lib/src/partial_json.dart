/// Tolerant parser for partial (streaming) JSON. Returns the best-effort value
/// of what has arrived so far; never throws. Incomplete trailing strings are
/// kept (truncated); incomplete literals/numbers are dropped.
class PartialJsonResult {
  final Object? value;
  final bool complete;
  const PartialJsonResult(this.value, this.complete);
}

PartialJsonResult parsePartialJson(String s) {
  final p = _P(s);
  try {
    p.ws();
    final v = p.value();
    p.ws();
    return PartialJsonResult(v, !p.truncated && p.i >= s.length && p.ok);
  } catch (_) {
    return const PartialJsonResult(null, false);
  }
}

class _P {
  final String s;
  int i = 0;
  bool truncated = false;
  bool ok = true;
  _P(this.s);
  static const _drop = Object();

  bool get eof => i >= s.length;
  void ws() {
    while (!eof && ' \n\r\t'.contains(s[i])) {
      i++;
    }
  }

  Object? value() {
    ws();
    if (eof) {
      truncated = true;
      return null;
    }
    final c = s[i];
    if (c == '{') return obj();
    if (c == '[') return arr();
    if (c == '"') return str();
    return lit();
  }

  Object? lit() {
    final st = i;
    while (!eof && !',}] \n\r\t'.contains(s[i])) {
      i++;
    }
    final t = s.substring(st, i);
    if (eof) truncated = true;
    if (t == 'true') return true;
    if (t == 'false') return false;
    if (t == 'null') return null;
    final n = num.tryParse(t);
    if (n != null &&
        !(eof && (t.endsWith('.') || t.endsWith('e') || t.endsWith('-')))) {
      if (eof) {
        return n; // may still grow; keep best effort
      }
      return n;
    }
    if (!eof) ok = false;
    return _drop;
  }

  String str() {
    i++; // opening quote
    final b = StringBuffer();
    while (!eof) {
      final c = s[i];
      if (c == '"') {
        i++;
        return b.toString();
      }
      if (c == r'\') {
        if (i + 1 >= s.length) {
          truncated = true;
          i = s.length;
          return b.toString();
        }
        final n = s[i + 1];
        switch (n) {
          case 'n':
            b.write('\n');
            i += 2;
            continue;
          case 't':
            b.write('\t');
            i += 2;
            continue;
          case 'r':
            b.write('\r');
            i += 2;
            continue;
          case 'b':
            b.write('\b');
            i += 2;
            continue;
          case 'f':
            b.write('\f');
            i += 2;
            continue;
          case 'u':
            if (i + 6 > s.length) {
              truncated = true;
              i = s.length;
              return b.toString();
            }
            final cp = int.tryParse(s.substring(i + 2, i + 6), radix: 16);
            if (cp == null) {
              ok = false;
              i += 6;
              continue;
            }
            b.writeCharCode(cp);
            i += 6;
            continue;
          default:
            b.write(n);
            i += 2;
            continue;
        }
      }
      b.write(c);
      i++;
    }
    truncated = true;
    return b.toString();
  }

  Map<String, Object?> obj() {
    final m = <String, Object?>{};
    i++;
    while (true) {
      ws();
      if (eof) {
        truncated = true;
        return m;
      }
      if (s[i] == '}') {
        i++;
        return m;
      }
      if (s[i] == ',') {
        i++;
        continue;
      }
      if (s[i] != '"') {
        ok = false;
        i++;
        continue;
      }
      final k = str();
      if (truncated) return m; // key incomplete: drop
      ws();
      if (eof) {
        truncated = true;
        return m;
      }
      if (s[i] != ':') {
        ok = false;
        return m;
      }
      i++;
      final v = value();
      if (!identical(v, _drop) &&
          !(v == null && truncated && eof && _lastWasBare())) {
        m[k] = v;
      }
    }
  }

  bool _lastWasBare() => false;

  List<Object?> arr() {
    final l = <Object?>[];
    i++;
    while (true) {
      ws();
      if (eof) {
        truncated = true;
        return l;
      }
      if (s[i] == ']') {
        i++;
        return l;
      }
      if (s[i] == ',') {
        i++;
        continue;
      }
      final v = value();
      if (!identical(v, _drop)) l.add(v);
      if (truncated && eof) return l;
    }
  }
}
