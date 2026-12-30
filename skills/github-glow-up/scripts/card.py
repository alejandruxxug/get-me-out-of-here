"""Animated SVG cards for a GitHub profile README. Only needs Python 3.

Import it from your own script:

    from card import card, sprite, preview
    card("cards/my-game.svg", title="My Game", line="One sentence about it", tags=["Go", "pixel art"],
         accent="#4fc96b", label="What the animation shows, for screen readers",
         css=".x{animation:x 1s infinite alternate}@keyframes x{to{transform:translateX(40px)}}",
         scene='<rect class="x" x="40" y="80" width="40" height="40" fill="#4fc96b"/>')
    preview("cards", "preview.html", [500, 3000, 7000])

Or run it to see an example:  python3 card.py example
"""
import base64, json, re, sys
from html import escape
from pathlib import Path

MONO = "ui-monospace,SFMono-Regular,Menlo,Consolas,'Liberation Mono',monospace"
BAR = 92  # height of the caption under the scene

def card(path, title, line, tags, accent, label, scene, css="", w=480, h=330, bg="#0d0f14"):
    """w=960, h=392 is a good wide card. The scene is w by h-92, drawn from the top left."""
    y, x, chips = h - BAR, 22, ""
    for t in tags:
        cw = len(t) * 7.3 + 16
        chips += (f'<rect x="{x:.0f}" y="{y+59}" width="{cw:.0f}" height="20" rx="4" fill="{accent}" fill-opacity=".16"/>'
                  f'<text x="{x+8:.0f}" y="{y+73}" font-size="12" fill="{accent}">{escape(t)}</text>')
        x += cw + 8
    for name, text, size in (("title", title, 11), ("line", line, 7.9)):
        if 22 + len(text) * size > w - 44: print(f"warning: the {name} may be too long: {text}")
    svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{escape(label)}" font-family="{MONO}">
<style>image{{image-rendering:pixelated}}{css}@media (prefers-reduced-motion:reduce){{*{{animation:none!important}}}}</style>
<clipPath id="card"><rect width="{w}" height="{h}" rx="14"/></clipPath><clipPath id="scene"><rect width="{w}" height="{y}"/></clipPath>
<g clip-path="url(#card)"><rect width="{w}" height="{h}" fill="{bg}"/><g clip-path="url(#scene)">{scene}</g>
<rect y="{y}" width="{w}" height="{BAR}" fill="#14171f"/><rect y="{y}" width="{w}" height="3" fill="{accent}"/>
<text x="22" y="{y+29}" font-size="18" font-weight="700" fill="#f2f0e6">{escape(title)}</text>
<text x="22" y="{y+48}" font-size="13" fill="#a9adba">{escape(line)}</text>{chips}
<path d="M{w-34} {y+20}v18l14-9z" fill="{accent}"/></g>
<rect x=".75" y=".75" width="{w-1.5}" height="{h-1.5}" rx="13.5" fill="none" stroke="#fff" stroke-opacity=".13" stroke-width="1.5"/></svg>'''
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(svg, encoding="utf-8")
    print(path, len(svg) // 1024, "KB")

def data_uri(png):
    """A PNG as text, because an SVG inside a README can't load other files."""
    return "data:image/png;base64," + base64.b64encode(Path(png).read_bytes()).decode()

def sprite(png, frames, fw, fh, x=0, y=0, scale=2, seconds=1.0, cls="sprite"):
    """A horizontal sprite sheet that plays in a loop. Returns (css, svg). Use a different cls for each one."""
    w, h, total = fw * scale, fh * scale, fw * scale * frames
    css = f".{cls}{{animation:{cls} {seconds}s steps({frames}) infinite}}@keyframes {cls}{{to{{transform:translateX(-{total}px)}}}}"
    svg = f'<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><image class="{cls}" href="{data_uri(png)}" width="{total}" height="{h}"/></svg>'
    return css, svg

def preview(folder, out, times):
    """A page with every card frozen at each time (milliseconds), so you can look at the animation in still pictures."""
    cards = {p.stem: re.sub(r'(viewBox="0 0 (\d+) \d+") width="\d+" height="\d+"', r'\1 width="\2"', p.read_text(encoding="utf-8"), count=1)
             for p in sorted(Path(folder).glob("*.svg"))}
    Path(out).write_text('<!doctype html><meta charset="utf-8"><body style="background:#0d1117;color:#ccc;font:14px monospace"><script>const C='
        + json.dumps(cards).replace("</", "<\\/") + ",T=" + json.dumps(times) + ''';
for (const t of T) { const p = document.createElement("p"); p.textContent = t + " ms"; document.body.append(p);
  for (const n in C) { const d = document.createElement("span"); d.style = "display:inline-block;margin:4px"; document.body.append(d);
    const s = d.attachShadow({ mode: "open" }); s.innerHTML = C[n]; s.getAnimations().forEach(a => { a.pause(); a.currentTime = t; }); } }
</script>''', encoding="utf-8")
    print("open", out)

if __name__ == "__main__" and sys.argv[1:] == ["example"]:
    card("example/hello.svg", "Hello", "A ball that bounces", ["SVG", "CSS"], "#4fc96b", "A green ball bounces.",
         '<circle class="b" cx="240" cy="60" r="24" fill="#4fc96b"/><rect y="226" width="480" height="12" fill="#2f6b3a"/>',
         ".b{animation:b .6s cubic-bezier(.4,0,1,.6) infinite alternate}@keyframes b{to{transform:translateY(142px)}}")
    preview("example", "example/preview.html", [0, 300, 600])
