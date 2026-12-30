#!/usr/bin/env python3
"""S5 检查：action(focus/goto) + foldable + states + #11 触摸滑动 + #12 左区点击回退

目标：bench/build/s5.export.html
用法: python3 bench/checks/check_s5.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import chrome, export_html, rel, report  # noqa: E402
TARGET = export_html("s5.export.html")


PROBE = r"""
(async function () {
  const out = {};
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:-9999px;width:1280px;height:720px;border:0';
  frame.src = TARGET;
  document.body.appendChild(frame);
  await new Promise((r) => { frame.onload = r; });
  await new Promise((r) => setTimeout(r, 400));
  const doc = frame.contentDocument;
  const win = frame.contentWindow;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  // headless 虚拟时间不推进过渡 → 关掉过渡只测最终态
  const kill = doc.createElement('style');
  kill.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}';
  doc.head.appendChild(kill);

  const slides = () => [...doc.querySelectorAll('.slide')];
  const idx = () => slides().findIndex((s) => s.classList.contains('active')) + 1;
  const cur = () => slides()[idx() - 1];
  const el = (id) => doc.querySelector('.slide [data-id="' + id + '"]');
  const click = (node, x, y) => node.dispatchEvent(new win.MouseEvent('click', { bubbles: true, clientX: x || 600, clientY: y || 300 }));
  const opacity = (n) => +getComputedStyle(n).opacity;
  const activeIds = () => [...cur().querySelectorAll('.active')].map((n) => n.getAttribute('data-id'));

  // ── 1. 点击聚焦（focusGroup） ──
  out.start = idx();
  click(el('s1-c1-t'));                                  // 点卡片 A 的文字
  out.focus1_active = activeIds();                       // 底 + 文字都 active
  out.focus1_spotlight = cur().classList.contains('spotlight');
  out.focus1_otherOpacity = +opacity(el('s1-c2-bg')).toFixed(2);   // 其它卡片淡化 0.34

  click(el('s1-c2-bg'));                                 // 换点 B
  out.focus2_active = activeIds();
  out.focus2_prevCleared = !el('s1-c1-bg').classList.contains('active');

  click(el('s1-c2-bg'));                                 // 再点 B → 取消
  out.focus3_active = activeIds();
  out.focus3_spotlightOff = !cur().classList.contains('spotlight');
  out.focus3_opacityBack = +opacity(el('s1-c2-bg')).toFixed(2);

  // ── 2. goto ──
  click(doc.body, 1100, 300);                            // 右区空白点击 → 下一页
  out.afterBlankClickTo2 = idx();

  // 先回到 s1 再前进（确保点击 s2-e1）
  const key = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));
  key('Home'); await wait(60);
  key('ArrowRight'); await wait(60);                     // 到 s2
  out.atS2 = idx();
  click(el('s2-e1'));
  await wait(80);
  out.afterGoto = idx();                                 // 3

  // ── 3. 折叠 ──
  out.fold_hiddenAtStart = el('s3-x1').classList.contains('fold-hidden');   // true
  out.fold_visibleAtStart = getComputedStyle(el('s3-x1')).display;
  click(el('s3-trig'));
  await wait(60);
  out.fold_afterClick_hidden = el('s3-x1').classList.contains('fold-hidden'); // false
  out.fold_afterClick_label = el('s3-trig').textContent.trim();               // 收起 ▲
  out.fold_afterClick_display = getComputedStyle(el('s3-x1')).display;
  out.fold_afterClick_visible = getComputedStyle(el('s3-x1')).display !== 'none';
  click(el('s3-trig'));
  await wait(60);
  out.fold_afterSecond_hidden = el('s3-x1').classList.contains('fold-hidden'); // true
  out.fold_afterSecond_label = el('s3-trig').textContent.trim();               // 展开更多 ▼

  // ── 4. states / transition 落到 CSS ──
  const css = [...doc.querySelectorAll('style')].map((s) => s.textContent).join('\n');
  out.hasHoverRule = /\.e-s3-h1:hover\{[^}]*border-color:#22d3ee/.test(css);
  out.hasActiveRule = /\.e-s3-h1\.active\{[^}]*box-shadow/.test(css);
  out.hasStateTransition = /\.e-s3-h1\{[^}]*transition:border-color 220ms ease/.test(css);
  el('s3-h1').classList.add('active');
  out.activeRuleApplied = +getComputedStyle(el('s3-h1')).boxShadow !== 0 &&
    getComputedStyle(el('s3-h1')).boxShadow.indexOf('rgb(34, 211, 238)') >= 0;
  el('s3-h1').classList.remove('active');

  // ── 5. #12 左区点击回退 ──
  key('Home'); await wait(60);                            // 回第 1 页
  click(doc.body, 100, 300);                             // 左 8% → 应该不动（第 1 页）
  await wait(60);
  out.leftClickAtFirst = idx();
  click(doc.body, 1100, 300);                            // 右区 → 下一页
  await wait(60);
  out.rightClickFromFirst = idx();                       // 2
  click(doc.body, 100, 300);                             // 左区 → 上一页
  await wait(60);
  out.leftClickBack = idx();                             // 1
  click(doc.body, Math.round(win.innerWidth * 0.5), 300); // 中间 50% → 下一页
  await wait(60);
  out.midClickForward = idx();                           // 2

  // ── 6. #11 触摸滑动 ──
  function swipe(dx) {
    const t0 = { clientX: 600, clientY: 300 };
    const t1 = { clientX: 600 + dx, clientY: 305 };
    const a = new win.Event('touchstart', { bubbles: true });
    Object.defineProperty(a, 'touches', { value: [t0] });
    Object.defineProperty(a, 'changedTouches', { value: [t0] });
    doc.dispatchEvent(a);
    const b = new win.Event('touchend', { bubbles: true });
    Object.defineProperty(b, 'touches', { value: [] });
    Object.defineProperty(b, 'changedTouches', { value: [t1] });
    doc.dispatchEvent(b);
  }
  key('Home'); await wait(60);
  out.swipe_start = idx();                               // 1
  swipe(-120); await wait(60);                           // 左滑 → 下一页
  out.swipe_left = idx();                                // 2
  swipe(120); await wait(60);                             // 右滑 → 上一页
  out.swipe_right = idx();                               // 1
  swipe(-30); await wait(60);                             // 小于 56px 阈值 → 不动
  out.swipe_small = idx();                               // 1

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
    ("起始在第 1 页", "start", 1),
    ("点卡片文字 → 组内两元素都 active", "focus1_active", ["s1-c1-bg", "s1-c1-t"]),
    ("聚焦时页加 spotlight", "focus1_spotlight", True),
    ("其它卡片淡化到 .34", "focus1_otherOpacity", 0.34),
    ("换点 B → 只 B 组 active", "focus2_active", ["s1-c2-bg", "s1-c2-t"]),
    ("A 的 active 已清除", "focus2_prevCleared", True),
    ("再点 B → 取消聚焦", "focus3_active", []),
    ("取消后 spotlight 关闭", "focus3_spotlightOff", True),
    ("取消后不透明度回到 1", "focus3_opacityBack", 1.0),
    ("右区空白点击 → 下一页", "afterBlankClickTo2", 2),
    ("Home 后 → 前进到 s2", "atS2", 2),
    ("点 goto 元素 → 跳到第 3 页", "afterGoto", 3),
    ("折叠目标初始带 fold-hidden", "fold_hiddenAtStart", True),
    ("折叠目标初始 display:none", "fold_visibleAtStart", "none"),
    ("点折叠开关 → 展开", "fold_afterClick_hidden", False),
    ("展开后文案变「收起 ▲」", "fold_afterClick_label", "收起 ▲"),
    ("展开后可见（display 不再是 none）", "fold_afterClick_visible", True),
    ("再点 → 收回", "fold_afterSecond_hidden", True),
    ("收回后文案变「展开更多 ▼」", "fold_afterSecond_label", "展开更多 ▼"),
    (":hover 规则已生成", "hasHoverRule", True),
    (".active 规则已生成", "hasActiveRule", True),
    ("元素带 transition（含属性列表）", "hasStateTransition", True),
    (".active 规则真的生效（box-shadow）", "activeRuleApplied", True),
    ("第 1 页左区点击不动", "leftClickAtFirst", 1),
    ("右区点击 → 下一页", "rightClickFromFirst", 2),
    ("左区点击 → 上一页", "leftClickBack", 1),
    ("中间 50% 点击 → 下一页", "midClickForward", 2),
    ("滑动手势前后：起点 1", "swipe_start", 1),
    ("左滑 → 下一页", "swipe_left", 2),
    ("右滑 → 上一页", "swipe_right", 1),
    ("小距离滑动不翻页", "swipe_small", 1),
]


def main() -> int:
    o = probe()
    rows, passed = [], 0
    for label, key, exp in CHECKS:
        got = o.get(key)
        ok = got == exp
        passed += ok
        rows.append((label, key, exp, got, ok))

    lines = [
        "# S5 检查报告（action / foldable / states + 触摸滑动 + 左区回退）\n",
        f"- 目标：`{rel(TARGET)}`（`bench/build/s5.hppt.json`）",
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
    (report("report-s5.md")).write_text("\n".join(lines) + "\n", encoding="utf-8")

    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<32} 期望={exp!r:<34} 实际={got!r}")
    print(f"\n{passed}/{len(CHECKS)} 通过 → bench/reports/report-s5.md")
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
