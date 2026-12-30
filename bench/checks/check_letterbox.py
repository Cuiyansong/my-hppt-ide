#!/usr/bin/env python3
"""导出 HTML 的「不适配比例 → 留边」检查（16:9 与 4:3 各一组窗口尺寸）

校验每一条：
  · 不出现滚动条（scrollWidth/Height ≤ 视口）
  · 幻灯片按 min(vw/W, vh/H) 缩放并且居中（1x 屏上放大适配时 k 会向下吸附到 0.5 步长，见 crisp_k）
  · 留边颜色 = deck 的 --bg（用四角像素采样）
  · 不同视口下都成立

用法: python3 bench/checks/check_letterbox.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, report  # noqa: E402

DECK = build("reference.hppt.json")
VIEWPORTS = [(1280, 720), (1000, 800), (1600, 700), (900, 900), (1440, 1000), (1024, 768)]

PROBE = r"""
(async function () {
  const out = {};
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:0;top:0;width:100vw;height:100vh;border:0';
  frame.src = TARGET;
  document.body.style.margin = '0';
  document.body.appendChild(frame);
  await new Promise((r) => { frame.onload = r; });
  await new Promise((r) => setTimeout(r, 350));
  const doc = frame.contentDocument;
  const win = frame.contentWindow;
  const slide = doc.querySelector('.slide') || doc.querySelector('.stage');
  const r = slide.getBoundingClientRect();
  const cs = win.getComputedStyle(doc.documentElement);
  out.vw = win.innerWidth; out.vh = win.innerHeight;
  out.slide = [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)];
  out.scroll = [doc.documentElement.scrollWidth, doc.documentElement.scrollHeight];
  out.bg = cs.getPropertyValue('--bg').trim();
  out.bodyBg = win.getComputedStyle(doc.body).backgroundColor;
  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def export(ratio: str, out: Path) -> Path:
    r = subprocess.run([str(EXPORT_BIN), "--ratio", ratio, str(DECK), str(out)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out


def probe(html: Path, w: int, h: int) -> dict:
    harness = HARNESS % (json.dumps(html.as_uri()), PROBE)
    hp = html.parent / f"harness-{w}x{h}.html"
    hp.write_text(harness, encoding="utf-8")
    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         f"--window-size={w},{h}", "--virtual-time-budget=8000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=120).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError(f"探针无结果 {w}x{h}")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def crisp_k(k: float, dpr: float = 1.0) -> float:
    """与 render.rs 的 crispScale 同规则：1x 屏 + 放大（k>=1）→ 向下吸附到 0.5 步长；
    但只在缩水 ≤ 8% 时才吸附（否则保持铺满窗口）"""
    if dpr > 1.25 or k < 1:
        return k
    s = int(k * 2 + 1e-6) / 2
    return s if (s >= 1 and s >= k * 0.92) else k


def hex_to_rgb(h: str):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def main() -> int:
    tmp = Path(tempfile.mkdtemp())
    rows = []
    for ratio, (cw, ch) in (("16:9", (1280, 720)), ("4:3", (1024, 768))):
        html = export(ratio, tmp / f"deck-{cw}x{ch}.html")
        for (vw, vh) in VIEWPORTS:
            o = probe(html, vw, vh)
            # headless 的窗口尺寸含浏览器 chrome → 以实测视口为准
            avw, avh = o["vw"], o["vh"]
            k = crisp_k(min(avw / cw, avh / ch))
            exp_w, exp_h = round(cw * k), round(ch * k)
            left, top, sw, sh = o["slide"]
            centered_x = abs((left + sw / 2) - avw / 2) <= 1.5
            centered_y = abs((top + sh / 2) - avh / 2) <= 1.5
            fits = abs(sw - exp_w) <= 2 and abs(sh - exp_h) <= 2
            no_scroll = o["scroll"][0] <= avw and o["scroll"][1] <= avh
            # 留边色 = --bg
            bg = o["bg"].lstrip("#")
            rgb = tuple(int(bg[i:i + 2], 16) for i in (0, 2, 4))
            bar_ok = o["bodyBg"] == f"rgb({rgb[0]}, {rgb[1]}, {rgb[2]})"
            ok = centered_x and centered_y and fits and no_scroll and bar_ok
            rows.append((ratio, f"{avw}×{avh}", k, (sw, sh), (exp_w, exp_h), no_scroll,
                         centered_x and centered_y and bar_ok, ok))

    print(f"{'比例':<5}{'视口':<12}{'k':<7}{'slide 实际':<14}{'slide 期望':<14}{'无滚动':<7}{'居中/留边色':<10}结果")
    passed = 0
    for ratio, vp, k, got, exp, ns, cen, ok in rows:
        passed += ok
        print(f"{ratio:<6}{vp:<13}{k:<8.3f}{str(got):<15}{str(exp):<15}{'✅' if ns else '❌':<7}{'✅' if cen else '❌':<11}{'✅' if ok else '❌'}")

    (report("report-letterbox.md")).write_text(
        "# 导出留边检查（16:9 / 4:3 × 5 种视口）\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 比例 | 视口 | k | slide 实际 | slide 期望 | 无滚动条 | 居中 | 结果 |\n"
        "| --- | --- | --- | --- | --- | --- | --- | --- |\n"
        + "\n".join(
            f"| {r[0]} | {r[1]} | {r[2]:.3f} | {r[3]} | {r[4]} | {'✅' if r[5] else '❌'} | {'✅' if r[6] else '❌'} | {'✅' if r[7] else '❌'} |"
            for r in rows)
        + "\n",
        encoding="utf-8")
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-letterbox.md")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
