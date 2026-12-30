#!/usr/bin/env python3
"""导出 HTML 的 chrome（导航/提示/目录/主题/页码）与参考样例的样式对齐检查

对照 `fixtures/reference-slide.html`（原始参考）逐项比对：
  · 几何：hint / nav / counter / theme-btn / outline-btn 的 rect
  · 计算样式：dots 7px、nav 按钮字号/内边距/圆角、outline li 字号、h3 颜色与字号
  · 翻页提示：文案逐字相同，且 300/900/5600ms 的 class 与 opacity 时序一致
  · 文字渐变：标题尾段（最后 40px 笔画）颜色偏紫（violet），与参考接近

用法: python3 bench/checks/check_chrome.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, export_html, ref_html, report  # noqa: E402

REF = ref_html()
DECK = build("reference.hppt.json")

# ── 探针：加载目标（iframe，视口 1280×633），开目录、量 rect 与 computed ──
PROBE = r"""
(function () {
  const out = {};
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:0;top:0;width:100vw;height:100vh;border:0';
  frame.src = TARGET;
  document.body.style.margin = '0';
  document.body.appendChild(frame);
  frame.onload = function () {
    setTimeout(function () {
      const doc = frame.contentDocument, win = frame.contentWindow;
      const R = (e) => { if (!e) return null; const r = e.getBoundingClientRect();
        return [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)]; };
      const C = (e, ...props) => { if (!e) return null; const c = win.getComputedStyle(e);
        return props.map((p) => c.getPropertyValue(p)).join('|'); };
      const hint = doc.querySelector('.hint');
      out.hintText = hint ? hint.textContent.trim() : null;
      out.hintRect = R(hint);
      out.navRect = R(doc.querySelector('.nav'));
      out.counterRect = R(doc.querySelector(__COUNTER__));
      out.themeRect = R(doc.querySelector(__THEME__));
      out.obtnRect = R(doc.querySelector(__OBTN__));
      // 取第 2 个圆点：第 1 个是当前页（.on 会 scale(1.25)），量不到基准直径
      const d0 = doc.querySelector('.dots i:nth-child(2)');
      out.dotSize = d0 ? Math.round(d0.getBoundingClientRect().width) : null;
      out.navBtn = C(doc.querySelector('.nav button'), 'font-size', 'padding-top', 'padding-left', 'border-radius');
      out.hintCss = C(hint, 'font-size', 'backdrop-filter', 'white-space');
      // 进度条：含量「已走部分」（参考是 .progress 自己，我们是 #progress 里的 <i>）
      const barFill = doc.querySelector(SEL_BAR);
      out.barFill = barFill ? (barFill.style.width || Math.round(barFill.getBoundingClientRect().width) + 'px') : null;
      const barBox = barFill ? barFill.parentElement : null;
      out.barTrack = barBox ? Math.round(barBox.getBoundingClientRect().width) : null;
      const btn = doc.querySelector(__OBTN__); if (btn) btn.click();
      setTimeout(function () {
        const ol = doc.querySelector(__OL__), li = ol.querySelector('li'), h3 = ol.querySelector('h3');
        out.ol = { bg: C(ol, 'background-color'), ac: C(ol, 'align-content'), z: C(ol, 'z-index'),
                   innerMax: C(doc.querySelector(__OLIN__), 'max-width') };
        out.li = { font: C(li, 'font-size'), pad: C(li, 'padding-top', 'padding-left') };
        out.h3 = { font: C(h3, 'font-size', 'font-weight', 'color') };
        // 注意：pre 要挂在**外层**文档上，--dump-dom 才看得到（iframe 内的 DOM 不在 dump 里）
        const pre = document.createElement('pre');
        pre.id = 'probe-result';
        pre.textContent = JSON.stringify(out);
        document.body.appendChild(pre);
      }, 300);
    }, 400);
  };
})();
"""

# hint 时序探针：关掉 transition 再采样（headless 的虚拟时间不推进 CSS transition）
TIMING = r"""
<script>setTimeout(function () {
  var h = document.querySelector('.hint'), cs = h && getComputedStyle(h);
  var pre = document.createElement('pre'); pre.id = 'timing-result';
  pre.textContent = JSON.stringify({ cls: h && h.className, opacity: cs && cs.opacity });
  document.body.appendChild(pre);
}, WAITMS);</script>
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""

NO_TRANSITION = "<style>*{transition:none!important;animation:none!important}</style></head>"


def static_deck() -> Path:
    """复制一份并关掉动效（`theme.motion=false`）。

    这两个检查比对的是**静态样式**（渐变尾段颜色 / 纯色标题覆盖）；封面标题的文字光带是
    check_motion.py 的地盘，开着动效会把 background-size/position 改掉。
    """
    d = json.loads(DECK.read_text(encoding="utf-8"))
    d.setdefault("theme", {})["motion"] = False
    out = build("reference-static.hppt.json")
    out.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
    return out


def export() -> Path:
    out = export_html("reference.export.html")
    r = subprocess.run([str(EXPORT_BIN), str(static_deck()), str(out)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out


def probe(html: Path, btn: str, counter: str, theme: str, ol: str, olin: str,
          bar: str = "#progress i") -> dict:
    script = (PROBE.replace("TARGET", json.dumps(html.resolve().as_uri() + "#1"))
              .replace("__OBTN__", json.dumps(btn)).replace("__COUNTER__", json.dumps(counter))
              .replace("__THEME__", json.dumps(theme)).replace("__OL__", json.dumps(ol))
              .replace("__OLIN__", json.dumps(olin))
              .replace("SEL_BAR", json.dumps(bar)))
    hp = build("harness-chrome.html")
    hp.write_text(HARNESS % (json.dumps(html.resolve().as_uri() + "#1"), script), encoding="utf-8")
    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--window-size=1280,720", "--virtual-time-budget=9000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针无结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def hint_timing(html: Path, ms: int) -> dict:
    src = html.read_text(encoding="utf-8").replace("</head>", NO_TRANSITION, 1)
    src = src.replace("</body>", TIMING.replace("WAITMS", str(ms)) + "</body>")
    hp = build("harness-timing.html")
    hp.write_text(src, encoding="utf-8")
    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--window-size=1280,720",
         f"--virtual-time-budget={ms + 3000}", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="timing-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError(f"时序探针无结果 {ms}ms")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def gradient_tail(html: Path, shot: Path) -> tuple:
    """第 1 页标题尾段（最后 40px 笔画）的平均色"""
    subprocess.run([chrome(), "--headless=new", "--disable-gpu", "--hide-scrollbars",
                    "--force-device-scale-factor=1", "--window-size=1280,720",
                    "--virtual-time-budget=4000", f"--screenshot={shot}",
                    html.resolve().as_uri() + "#1"], capture_output=True, timeout=180)
    from PIL import Image
    import statistics as st
    im = Image.open(shot).convert("RGB")
    px = im.load()
    w, h = im.size
    xs, ys = [], []
    for y in range(int(h * 0.33), int(h * 0.50)):
        for x in range(int(w * 0.03), int(w * 0.60)):
            r, g, b = px[x, y]
            if r + g + b > 200:
                xs.append(x); ys.append(y)
    if not xs:
        return (0, 0, 0)
    x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
    pts = [px[x, y] for y in range(y0, y1) for x in range(x1 - 40, x1) if sum(px[x, y]) > 200]
    if not pts:
        return (0, 0, 0)
    return tuple(round(st.mean(c[i] for c in pts)) for i in range(3))


def main():
    our = export()
    a = probe(REF, ".outline-btn", ".counter", ".theme-btn", ".outline", ".outline-inner",
              bar=".progress")
    b = probe(our, "#outline-btn", "#pg", "#theme-btn", "#outline", "#outline-inner")

    rows = []

    def cmp(name, got, want, tol=None):
        if isinstance(got, list) and isinstance(want, list) and tol is not None:
            ok = all(abs(x - y) <= tol for x, y in zip(got, want))
        else:
            ok = got == want
        print(f"  {'✅' if ok else '❌'} {name:26s} 参考={want!s:26s} 我们={got}")
        rows.append((name, ok))
        return ok

    print("\n① 文案与几何")
    cmp("hint 文案", b["hintText"], a["hintText"])
    for key, tol in (("hintRect", 0), ("counterRect", 0), ("themeRect", 0),
                     ("obtnRect", 0), ("navRect", 6)):
        cmp(key, b[key], a[key], tol)
    cmp("dot 直径", b["dotSize"], a["dotSize"])
    cmp("进度条填充占比", b["barFill"], a["barFill"])
    cmp("进度条轨道整宽", b["barTrack"], a["barTrack"])

    print("\n② 计算样式")
    cmp("nav 按钮 font/padding/radius", b["navBtn"], a["navBtn"])
    cmp("hint font/blur/nowrap", b["hintCss"], a["hintCss"])
    cmp("目录背景/居中/z/max-width", b["ol"], a["ol"])
    cmp("目录 li 字号/内边距", b["li"], a["li"])
    cmp("目录 h3 字号/字重/颜色", b["h3"], a["h3"])

    print("\n③ 翻页提示时序（关掉 transition 采样）")
    for ms in (300, 900, 5600):
        ra, rb = hint_timing(REF, ms), hint_timing(our, ms)
        cmp(f"{ms}ms class/opacity", f"{rb['cls']}/{rb['opacity']}", f"{ra['cls']}/{ra['opacity']}")

    print("\n④ 标题渐变（尾段笔画平均色，B 通道要明显高于 G = 偏紫）")
    tail_ref = gradient_tail(REF, build("chrome-ref.png"))
    tail_our = gradient_tail(our, build("chrome-ours.png"))
    ok = tail_our[2] > tail_our[1] + 40
    print(f"  {'✅' if ok else '❌'} 尾段颜色                   参考={tail_ref} 我们={tail_our}")
    rows.append(("标题渐变尾段偏紫", ok))
    ok2 = all(abs(x - y) <= 30 for x, y in zip(tail_our, tail_ref))
    print(f"  {'✅' if ok2 else '❌'} 尾段颜色接近参考                     容差 30")
    rows.append(("尾段颜色接近参考", ok2))

    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-chrome.md")
    (report("report-chrome.md")).write_text(
        "# chrome / 渐变对齐检查（对比 fixtures/reference-slide.html）\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows)
        + f"\n标题渐变尾段平均色：参考 {tail_ref} / 我们 {tail_our}\n",
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
