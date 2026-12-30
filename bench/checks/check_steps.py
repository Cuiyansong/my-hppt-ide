#!/usr/bin/env python3
"""S2 专项检查：transition + stepMode(reveal/focus) + spotlight

对 bench/build/steps.export.html 在 Chrome 里跑探针，逐条断言：
  · 过渡参数落到 CSS（--t-dur / transition-duration）
  · reveal 页：进入时全部隐藏 → 每次 → 多亮一组 → 走完才翻页
  · 方向感：后退时进入页带 from-top
  · focus 页：全部在场 → 每次 → 只高亮一组，其余淡化到 .34
  · 反向：← 先退步骤，再退页

用法: python3 bench/checks/check_steps.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import chrome, export_html, rel, report  # noqa: E402
TARGET = export_html("steps.export.html")


PROBE = r"""
(async function () {
  const out = {};
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:-9999px;width:1280px;height:720px;border:0';
  frame.src = TARGET;
  document.body.appendChild(frame);
  await new Promise((r) => { frame.onload = r; });
  await new Promise((r) => setTimeout(r, 500));
  const doc = frame.contentDocument;
  const win = frame.contentWindow;
  const key = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  const slides = () => [...doc.querySelectorAll('.slide')];
  const activeIdx = () => slides().findIndex((s) => s.classList.contains('active')) + 1;
  const cur = () => slides()[activeIdx() - 1];
  const opacity = (el) => +getComputedStyle(el).opacity;
  const steps = (slide) => [...slide.querySelectorAll('[data-step]')];
  const shownCount = (slide) => steps(slide).filter((e) => e.classList.contains('shown')).length;
  const activeCount = (slide) => steps(slide).filter((e) => e.classList.contains('active')).length;
  const dimmed = (slide) => steps(slide).filter((e) => e.classList.contains('shown') && opacity(e) < 0.6).length;

  // 过渡参数
  const first = slides()[0];
  out.transitionDuration = getComputedStyle(first).transitionDuration;
  out.transitionProperty = getComputedStyle(first).transitionProperty;
  out.tDist = getComputedStyle(doc.documentElement).getPropertyValue('--t-dist').trim();
  out.slideHasStepsModeClass = first.classList.contains('steps-mode');

  // headless 的虚拟时间不推进 CSS 过渡 → 读完过渡参数后把过渡关掉，只测「最终态」
  const kill = doc.createElement('style');
  kill.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}';
  doc.head.appendChild(kill);

  // ── reveal 页（第 1 页）──
  out.p1_index = activeIdx();
  out.p1_stepTotal = steps(cur()).length;         // 6 = 3 张卡 × (底 + 字)
  out.p1_shownAtStart = shownCount(cur());        // 0
  out.p1_opacityAtStart = opacity(steps(cur())[0]); // 0

  key('ArrowRight'); await wait(80);
  out.p1_shownAfter1 = shownCount(cur());         // 2（同 step 的两个元素）
  out.p1_indexAfter1 = activeIdx();               // 仍是 1
  out.p1_opacityAfter1 = +(opacity(steps(cur())[0]) > 0.5);

  key('ArrowRight'); await wait(80);
  out.p1_shownAfter2 = shownCount(cur());         // 4
  key('ArrowRight'); await wait(80);
  out.p1_shownAfter3 = shownCount(cur());         // 6

  // 走完步骤 → 再按一次翻到第 2 页
  key('ArrowRight'); await wait(400);
  out.afterRevealDone = activeIdx();              // 2

  // ── focus 页（第 2 页）──
  out.p2_stepTotal = steps(cur()).length;
  out.p2_shownAtStart = shownCount(cur());        // 6（全部在场）
  out.p2_activeAtStart = activeCount(cur());      // 0
  out.p2_dimmedAtStart = dimmed(cur());           // 0

  key('ArrowRight'); await wait(80);
  out.p2_activeAfter1 = activeCount(cur());       // 2
  out.p2_dimmedAfter1 = dimmed(cur());            // 4（其余淡化）
  out.p2_indexAfter1 = activeIdx();               // 仍 2

  key('ArrowRight'); await wait(60);
  out.p2_activeAfter2 = activeCount(cur());       // 2
  key('ArrowRight'); await wait(60);
  key('ArrowRight'); await wait(400);
  out.afterFocusDone = activeIdx();               // 3

  // ── 反向：从第 3 页 ← 回第 2 页，应带 from-top（后退方向），且步骤从零开始 ──
  key('ArrowLeft'); await wait(400);
  out.backIndex = activeIdx();                    // 2
  out.backFromTop = cur().classList.contains('from-top');
  out.backShown = shownCount(cur());              // 6（focus 页进入即全部在场）

  // 再 ← 回到第 1 页（reveal）：进入时全部隐藏
  key('ArrowLeft'); await wait(400);
  out.backToP1Index = activeIdx();                // 1
  out.backToP1Shown = shownCount(cur());          // 0

  // reveal 页里先亮两步，再 ← 一次只退一步
  key('ArrowRight'); await wait(40);
  key('ArrowRight'); await wait(60);
  out.p1_shownBeforeBack = shownCount(cur());     // 4
  key('ArrowLeft'); await wait(60);
  out.p1_shownAfterBack = shownCount(cur());      // 2
  out.p1_indexAfterBack = activeIdx();            // 仍 1

  // 普通页（第 3 页）：无步骤，直接翻
  key('End'); await wait(400);
  out.endIndex = activeIdx();                     // 3
  out.p3_stepTotal = steps(cur()).length;         // 0
  key('ArrowRight'); await wait(200);
  out.stayOnLast = activeIdx();                   // 3
  key('ArrowLeft'); await wait(300);
  out.leftFromLast = activeIdx();                 // 2

  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"><style>body{margin:0}</style></head>
<body><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def probe() -> dict:
    html = HARNESS % (json.dumps(TARGET.as_uri()), PROBE)
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False, encoding="utf-8") as f:
        f.write(html)
        harness = Path(f.name)
    try:
        dom = subprocess.run(
            [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
             "--virtual-time-budget=20000", "--dump-dom", harness.as_uri()],
            capture_output=True, text=True, timeout=180,
        ).stdout
    finally:
        harness.unlink(missing_ok=True)
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))


CHECKS = [
    ("过渡时长 = 340ms×3", "transitionDuration", "0.34s, 0.34s, 0.34s"),
    ("过渡属性含 transform", "transitionProperty", None),   # 下面单独检查
    ("--t-dist = 14px", "tDist", "14px"),
    ("reveal：起始 0 个 shown", "p1_shownAtStart", 0),
    ("reveal：起始 opacity 0", "p1_opacityAtStart", 0),
    ("reveal：→1 步后 2 个 shown 且不翻页", "p1_shownAfter1", 2),
    ("reveal：→1 步后停在第 1 页", "p1_indexAfter1", 1),
    ("reveal：→1 步后 opacity 变 1", "p1_opacityAfter1", 1),
    ("reveal：→2 步后 4 个 shown", "p1_shownAfter2", 4),
    ("reveal：→3 步后 6 个 shown", "p1_shownAfter3", 6),
    ("reveal：走完再 → 翻到第 2 页", "afterRevealDone", 2),
    ("focus：进入即 6 个全在场", "p2_shownAtStart", 6),
    ("focus：进入时 0 个 active", "p2_activeAtStart", 0),
    ("focus：进入时不淡化", "p2_dimmedAtStart", 0),
    ("focus：→1 步后 2 个 active", "p2_activeAfter1", 2),
    ("focus：→1 步后其余 4 个淡化", "p2_dimmedAfter1", 4),
    ("focus：→1 步后仍停在第 2 页", "p2_indexAfter1", 2),
    ("focus：→2 步后仍是 2 个 active", "p2_activeAfter2", 2),
    ("focus：走完再 → 翻到第 3 页", "afterFocusDone", 3),
    ("← 回第 2 页", "backIndex", 2),
    ("← 进入页带 from-top", "backFromTop", True),
    ("focus 页进入即全部在场", "backShown", 6),
    ("再 ← 回第 1 页", "backToP1Index", 1),
    ("reveal 页回退后重置为 0 shown", "backToP1Shown", 0),
    ("reveal：亮 2 步后 ← 只退一步（4→2）", "p1_shownAfterBack", 2),
    ("reveal：← 退步骤不翻页", "p1_indexAfterBack", 1),
    ("End 到第 3 页", "endIndex", 3),
    ("普通页无步骤", "p3_stepTotal", 0),
    ("末页再 → 不动", "stayOnLast", 3),
    ("末页 ← 回第 2 页", "leftFromLast", 2),
]


def main() -> int:
    o = probe()
    rows, passed = [], 0
    for label, key, exp in CHECKS:
        got = o.get(key)
        if key == "transitionProperty":
            ok = "transform" in str(got) and "opacity" in str(got)
            exp = "含 transform+opacity"
        else:
            ok = got == exp
        passed += ok
        rows.append((label, key, exp, got, ok))

    lines = [
        "# S2 检查报告（transition / stepMode / spotlight）\n",
        f"- 目标：`{rel(TARGET)}`（由 `bench/build/steps.hppt.json` 导出）",
        f"## 结果：{passed} / {len(CHECKS)} 通过\n",
        "| 检查 | 字段 | 期望 | 实际 | 结果 |",
        "| --- | --- | --- | --- | --- |",
    ]
    for label, key, exp, got, ok in rows:
        lines.append(f"| {label} | `{key}` | `{exp}` | `{got}` | {'✅' if ok else '❌'} |")
    lines.append("\n## 原始观测\n")
    lines.append("| 字段 | 值 |")
    lines.append("| --- | --- |")
    for k in sorted(o):
        lines.append(f"| `{k}` | `{o[k]}` |")

    (report("report-steps.md")).write_text("\n".join(lines) + "\n", encoding="utf-8")

    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<34} 期望={exp!r:<18} 实际={got!r}")
    print(f"\n{passed}/{len(CHECKS)} 通过 → bench/reports/report-steps.md")
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
