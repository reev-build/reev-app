#!/usr/bin/env python3
"""Extract REEV design tokens from packages/ui/src/styles.css into tokens.resolved.json.

Resolves the full CSS cascade for the two shipped themes:
  zaiLight = :root + @theme + .theme-zai-light
  zaiDark  = :root + @theme + .dark + .theme-zai-dark
var() refs fall back to the Tailwind v4 default palette (oklch) JSON.
color-mix(in oklab, ...) is evaluated with premultiplied-alpha oklab
interpolation (the CSS Color 5 algorithm), so both `X N%, transparent`
(alpha scaling) and two-color mixes (usage heatmap) resolve exactly.
oklch() primitives are converted to sRGB (clamped).
"""
import json, re, sys, math

def parse_blocks(css):
    def block(name):
        m = re.search(r'(?m)^' + re.escape(name) + r'\s*\{', css)
        if not m: return {}
        i = m.end(); depth = 1; start = i
        while depth:
            if css[i] == '{': depth += 1
            elif css[i] == '}': depth -= 1
            i += 1
        body = re.sub(r'/\*.*?\*/', '', css[start:i-1], flags=re.S)
        out = {}
        for k, v in re.findall(r'(--[\w-]+)\s*:\s*([^;]+);', body):
            out[k] = ' '.join(v.split())
        return out
    return {n: block(n) for n in (':root', '@theme', '.dark', '.theme-zai-light', '.theme-zai-dark')}

# ---------- color parsing ----------
def clamp(x, lo=0.0, hi=1.0): return lo if x < lo else hi if x > hi else x

def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4

def linear_to_srgb(c):
    return 12.92 * c if c <= 0.0031308 else 1.055 * (c ** (1 / 2.4)) - 0.055

def srgb_to_oklab(r, g, b):
    r, g, b = srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)
    l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b
    m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b
    s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b
    l, m, s = math.copysign(abs(l) ** (1/3), l), math.copysign(abs(m) ** (1/3), m), math.copysign(abs(s) ** (1/3), s)
    return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)

def oklab_to_srgb(L, a, b):
    l_ = L + 0.3963377774 * a + 0.2158037573 * b
    m_ = L - 0.1055613458 * a - 0.0638541728 * b
    s_ = L - 0.0894841775 * a - 1.2914855480 * b
    l, m, s = l_ ** 3, m_ ** 3, s_ ** 3
    r = +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s
    g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s
    bl = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
    return (clamp(linear_to_srgb(clamp(r))), clamp(linear_to_srgb(clamp(g))), clamp(linear_to_srgb(clamp(bl))))

def parse_oklch(s):
    m = re.match(r'oklch\(\s*([\d.]+)%?\s+([\d.]+)\s+([\d.]+)(?:\s*/\s*([\d.]+%?))?\s*\)', s)
    L = float(m.group(1)); L = L / 100 if L > 1 else L
    C, H = float(m.group(2)), math.radians(float(m.group(3)))
    alpha = 1.0
    if m.group(4):
        a = m.group(4); alpha = float(a[:-1]) / 100 if a.endswith('%') else float(a)
    r, g, b = oklab_to_srgb(L, C * math.cos(H), C * math.sin(H))
    return (r, g, b, alpha)

def parse_color(s, resolve):
    """Return (r,g,b,a) floats 0..1, or None if not a color."""
    s = s.strip()
    if s.startswith('var('):
        inner = s[4:].rstrip(')').strip()
        name, _, fb = inner.partition(',')
        return parse_color(resolve(name.strip()) or fb.strip(), resolve)
    if s.startswith('#'):
        h = s[1:]
        if len(h) == 3: r, g, b = (int(c*2, 16) for c in h); a = 255
        elif len(h) == 4: r, g, b, a = (int(c*2, 16) for c in h)
        elif len(h) == 6: r, g, b = int(h[0:2],16), int(h[2:4],16), int(h[4:6],16); a = 255
        elif len(h) == 8: r, g, b, a = int(h[0:2],16), int(h[2:4],16), int(h[4:6],16), int(h[6:8],16)
        else: raise ValueError('bad hex ' + s)
        return (r/255, g/255, b/255, a/255)
    m = re.match(r'rgba?\((.*)\)\s*$', s, re.S)
    if m:
        body = m.group(1).strip()
        if ',' in body:
            parts = [p.strip() for p in body.split(',')]
        else:
            parts = body.replace('/', ' / ').split()
            parts = [p for p in parts if p != '/'] if '/' not in body else [p.strip() for p in re.split(r'\s+|/', body) if p.strip()]
        def chan(x):
            return float(x[:-1]) * 2.55 / 255 if x.endswith('%') else float(x) / 255
        r, g, b = chan(parts[0]), chan(parts[1]), chan(parts[2])
        a = 1.0
        if len(parts) > 3:
            x = parts[3]; a = float(x[:-1]) / 100 if x.endswith('%') else float(x)
        return (clamp(r), clamp(g), clamp(b), clamp(a))
    if s.startswith('oklch'):
        return parse_oklch(s)
    if s.startswith('color-mix'):
        m = re.match(r'color-mix\(\s*in\s+(\w[\w-]*)\s*,\s*(.*)\)\s*$', s, re.S)
        if not m: raise ValueError('unsupported color-mix: ' + s)
        space = m.group(1)
        body = m.group(2)
        # split top-level comma
        depth = 0; idx = None
        for i, ch in enumerate(body):
            if ch == '(': depth += 1
            elif ch == ')': depth -= 1
            elif ch == ',' and depth == 0: idx = i; break
        first, second = body[:idx].strip(), body[idx+1:].strip()
        def split_pct(x):
            m2 = re.match(r'(.*?)\s+([\d.]+)%\s*$', x, re.S)
            return (m2.group(1), float(m2.group(2)) / 100) if m2 else (x, None)
        ca, pa = split_pct(first); cb, pb = split_pct(second)
        A = (0.0, 0.0, 0.0, 0.0) if ca == 'transparent' else parse_color(ca, resolve)
        B = (0.0, 0.0, 0.0, 0.0) if cb == 'transparent' else parse_color(cb, resolve)
        if pa is None and pb is None: pa = pb = 0.5
        elif pa is None: pa = 1 - pb
        elif pb is None: pb = 1 - pa
        if pa + pb < 1:
            alpha_mult = pa + pb; pa /= alpha_mult; pb /= alpha_mult
        else:
            alpha_mult = 1.0
        # premultiplied interpolation (CSS Color 5)
        if space in ('oklab', 'oklch'):
            la = srgb_to_oklab(A[0], A[1], A[2]); lb = srgb_to_oklab(B[0], B[1], B[2])
        else:  # srgb / srgb-linear approximated in gamma srgb for these alpha mixes
            la = (A[0], A[1], A[2]); lb = (B[0], B[1], B[2])
        pa_, pb_ = pa * A[3], pb * B[3]  # premultiply alpha into weights
        L = la[0] * pa_ + lb[0] * pb_
        a2 = la[1] * pa_ + lb[1] * pb_
        b2 = la[2] * pa_ + lb[2] * pb_
        alpha = clamp((pa * A[3] + pb * B[3]) * alpha_mult)
        total = pa_ + pb_
        if total > 1e-9:
            # unpremultiply: divide the premultiplied sum by the total weight
            L, a2, b2 = L / total, a2 / total, b2 / total
        if space in ('oklab', 'oklch'):
            r, g, b3 = oklab_to_srgb(L, a2, b2)
        else:
            r, g, b3 = clamp(L), clamp(a2), clamp(b2)
        return (r, g, b3, alpha)
    return None

def to_argb(c):
    a = round(clamp(c[3]) * 255); r = round(clamp(c[0]) * 255); g = round(clamp(c[1]) * 255); b = round(clamp(c[2]) * 255)
    return '#%02X%02X%02X%02X' % (a, r, g, b)

def dart_name(css_name):
    n = css_name
    if n.startswith('--color-'): n = n[len('--color-'):]
    elif n.startswith('--'): n = n[2:]
    parts = n.split('-')
    return parts[0] + ''.join(p[:1].upper() + p[1:] for p in parts[1:])

def main():
    css_path, tw_path, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
    css = open(css_path).read()
    blocks = parse_blocks(css)
    tw = json.load(open(tw_path))
    tw_colors = {'--color-' + k: v for k, v in tw.items()}
    tw_colors.setdefault('--color-white', '#ffffff')
    tw_colors.setdefault('--color-black', '#000000')

    def make_resolver(scope):
        def resolve(name, _depth=0):
            if _depth > 12: raise ValueError('var cycle at ' + name)
            for d in scope:
                if name in d: return d[name]
            if name in tw_colors: return tw_colors[name]
            return None
        return resolve

    themes = {
        'zaiLight': [blocks['.theme-zai-light'], blocks['@theme'], blocks[':root']],
        'zaiDark': [blocks['.theme-zai-dark'], blocks['.dark'], blocks['@theme'], blocks[':root']],
    }
    # class assignment
    DOMAIN_PREFIXES = ('trajectory', 'workflow', 'usageChart', 'contextBreakdown', 'usageHeatmap',
                       'remote', 'fileNode', 'skillNode', 'commandNode', 'subagentNode', 'sessionNode',
                       'pluginNode', 'pluginPaidPlanBadge', 'animatedGradientText')
    TERMINAL_PREFIX = 'terminal'
    out = {'meta': {'source': 'packages/ui/src/styles.css (ZCode 3.16.2)',
                    'cascade': {'zaiLight': ':root + @theme + .theme-zai-light',
                                'zaiDark': ':root + @theme + .dark + .theme-zai-dark'},
                    'uiFontSizePx': 14},
           'nonColors': {}, 'themes': {}, 'classes': {'ReevColors': [], 'ReevDomainColors': [], 'ReevTerminalColors': []}}
    for theme_name, scope in themes.items():
        merged = {}
        for d in reversed(scope): merged.update(d)
        resolve = make_resolver(scope)
        colors, non = {}, {}
        for name, raw in merged.items():
            val = raw
            for _ in range(12):
                m = re.fullmatch(r'var\((--[\w-]+)\s*(?:,[^)]*)?\)', val)
                if not m: break
                val = resolve(m.group(1)) or val
                if val == raw: break
                raw = val
            try:
                c = parse_color(val, resolve) if not val.startswith(('calc(', 'env(', 'ui-monospace')) else None
            except Exception as e:
                raise SystemExit('FAIL %s %s = %s : %s' % (theme_name, name, val, e))
            dn = dart_name(name)
            if c is not None:
                colors[dn] = to_argb(c)
                if dn.startswith(TERMINAL_PREFIX):
                    out['classes']['ReevTerminalColors'].append(dn)
                elif dn.startswith(DOMAIN_PREFIXES):
                    out['classes']['ReevDomainColors'].append(dn)
                elif name.startswith('--color-'):
                    out['classes']['ReevColors'].append(dn)
                else:
                    non[dn] = to_argb(c)  # colors without --color- prefix (animated gradients)
                    out['classes']['ReevDomainColors'].append(dn)
            else:
                non[dn] = val
        out['themes'][theme_name] = colors
        if theme_name == 'zaiLight': out['nonColors'] = non
        else:
            for k, v in non.items():
                if k not in out['nonColors']: out['nonColors'][k] = v
    for cls in out['classes']: out['classes'][cls] = sorted(set(out['classes'][cls]))
    json.dump(out, open(out_path, 'w'), indent=1, sort_keys=True)
    print('zaiLight colors:', len(out['themes']['zaiLight']), 'zaiDark colors:', len(out['themes']['zaiDark']))
    print('ReevColors:', len(out['classes']['ReevColors']), 'Domain:', len(out['classes']['ReevDomainColors']), 'Terminal:', len(out['classes']['ReevTerminalColors']))

if __name__ == '__main__':
    main()
