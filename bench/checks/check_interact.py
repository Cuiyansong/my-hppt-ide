#!/usr/bin/env python3
"""点击顺序 + hover 效果检查（bench/feature/interaction/interact.export.html）

对应 `bench/decks/build_interact_deck.py` 生成的 6 页基准 deck（s1/s2/s3/s6/s4/s5），断言：

  · s1 reveal 点击顺序：stepEffect 写到 data-step-effect；起始全隐藏；每按一次多亮一组，走完才翻页
  · s2 focus 点击顺序：进入即全部在场；每按一次高亮一组（3 个元素），其余淡化到 .34
  · s3 hover 效果：4 种 hover + 文字 hover 都落到 CSS（`:hover` 规则 + transition 220ms）
  · s6 hover 聚焦层级：hoverGroup 用 `:has()` 整组联动；pointer-events:none 让文字穿透；
       不写分组时只有自己变
  · s4 点击联动 + hover：点卡片 → 同 focusGroup 的底 + 文字一起 .active，其余淡化；再点取消
  · s5 自动播放顺序覆盖：order=[3,1,2] / durations=[2.5,2.0,2.0] 真的改变了播放顺序与间隔

用法: python3 bench/checks/check_interact.py
"""
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import chrome, feature, rel, report  # noqa: E402

TARGET = feature("interaction", "interact.export.html")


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
  const key = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));

  // headless 虚拟时间不推进过渡 → 读完 CSS 后关掉过渡，只测最终态
  const css = [...doc.querySelectorAll('style')].map((s) => s.textContent).join('\n');

  const slides = () => [...doc.querySelectorAll('.slide')];
  const idx = () => slides().findIndex((s) => s.classList.contains('active')) + 1;
  const cur = () => slides()[idx() - 1];
  const el = (id) => doc.querySelector('.slide [data-id="' + id + '"]');
  const steps = (s) => [...s.querySelectorAll('[data-step]')];
  const shown = (s) => steps(s).filter((e) => e.classList.contains('shown'));
  const shownIds = (s) => shown(s).map((e) => e.getAttribute('data-id')).sort();
  const activeIds = (s) => [...s.querySelectorAll('.active')].map((e) => e.getAttribute('data-id')).sort();
  const opacity = (n) => +getComputedStyle(n).opacity;
  const dimmed = (s) => steps(s).filter((e) => e.classList.contains('shown') && opacity(e) < 0.6).length;
  const click = (node) => node.dispatchEvent(new win.MouseEvent('click', { bubbles: true, clientX: 600, clientY: 300 }));
  const dot = (k) => {
    const d = doc.querySelectorAll('.dots i')[k];
    if (d) d.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
  };

  const kill = doc.createElement('style');
  kill.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}';
  doc.head.appendChild(kill);

  // ── 0. deck 结构 ──
  out.slideCount = slides().length;
  out.slideIds = slides().map((s) => s.getAttribute('data-slide-id'));

  // ── 1. s1：reveal 点击顺序 ──
  out.s1_stepEffect = ['1', '2', '3', '4'].map((n) =>
    el('s1-b' + n).getAttribute('data-step-effect'));         // fade-up / fade / none / fade-up
  out.s1_stepTotal = steps(cur()).length;                     // 12 = 4 组 × (底 + 两行字)
  out.s1_shownAtStart = shown(cur()).length;                  // 0
  key('ArrowRight'); await wait(60);
  out.s1_shownAfter1 = shownIds(cur());                       // step 1 的三个元素
  out.s1_indexAfter1 = idx();                                 // 仍第 1 页
  out.s1_stepCurrent = !!cur().querySelector('.step-current');
  key('ArrowRight'); await wait(40);
  key('ArrowRight'); await wait(40);
  key('ArrowRight'); await wait(60);
  out.s1_shownAfter4 = shown(cur()).length;                   // 12
  key('ArrowRight'); await wait(300);
  out.s1_afterDone = idx();                                   // 2

  // ── 2. s2：focus 点击顺序 ──
  out.s2_steps = steps(cur()).length;                         // 9 = 3 张卡 × 3 个元素
  out.s2_shownAtStart = shown(cur()).length;                  // 9（进入即全部在场）
  out.s2_activeAtStart = activeIds(cur()).length;             // 0
  key('ArrowRight'); await wait(60);
  out.s2_activeAfter1 = activeIds(cur());                     // card1 的三个元素
  out.s2_dimmedAfter1 = dimmed(cur());                        // 其余 6 个淡化
  out.s2_dimOpacity = +opacity(el('s2-c2')).toFixed(2);       // 0.34
  out.s2_spotlight = cur().classList.contains('spotlight');
  out.s2_indexAfter1 = idx();                                 // 仍第 2 页

  // ── 3. hover 规则落到 CSS（s3，第 3 页）──
  out.s3_h1_hover = /\.e-s3-h1:hover\{[^}]*border-color:#22d3ee/.test(css);
  out.s3_h2_hover = /\.e-s3-h2:hover\{[^}]*(transform:)?scale\(1\.03\)/.test(css);
  out.s3_h3_hover = /\.e-s3-h3:hover\{[^}]*box-shadow/.test(css);
  out.s3_h4_hover = /\.e-s3-h4:hover\{[^}]*background:#1d3a5c/.test(css);
  out.s3_link_hover = /\.e-s3-link:hover\{[^}]*text-decoration:underline/.test(css);
  out.s3_transition = /\.e-s3-h1\{[^}]*transition:border-color 220ms ease/.test(css);
  out.s3_hasHoverGroup = /:has\(\.e-s6-a-bg:hover\)/.test(css);

  // ── 4. s6：hover 聚焦层级（第 4 页）──
  out.ha_hoverGroups = [...doc.querySelectorAll('[data-hover-group="hc-a"]')].length;  // 3：底 + 两行字
  out.ha_hasGroupAttrOnBg = el('s6-a-bg').getAttribute('data-hover-group');            // hc-a
  out.ha_bgHoverViaHas = /\.stage:has\(\.e-s6-a-bg:hover\) \.e-s6-a-t1[^}]*color:#22d3ee/.test(css);
  out.ha_textHoverRule = /\.e-s6-a-t1:hover/.test(css);
  out.hb_pointerEventsText = getComputedStyle(el('s6-b-t1')).pointerEvents;            // none
  out.hb_pointerEventsBg = getComputedStyle(el('s6-b-bg')).pointerEvents;              // auto
  out.hb_bgHoverRule = /\.e-s6-b-bg:hover\{[^}]*background:#1d3a5c/.test(css);
  out.hc_noGroupAttr = el('s6-c-t1').getAttribute('data-hover-group');                 // null
  out.hc_cBgHoverRule = /\.e-s6-c-bg:hover\{[^}]*border-color:#22d3ee/.test(css);
  out.hc_textNoHoverRule = /\.e-s6-c-t1:hover/.test(css);                              // false

  // ── 5. s4：点击联动 + hover（第 5 页）──
  dot(4); await wait(120);
  out.s4_index = idx();                                       // 5
  out.s4_spotlightAtStart = cur().classList.contains('spotlight');
  click(el('s4-tx1')); await wait(80);                        // 点卡片文字
  out.s4_activeAfterClick = activeIds(cur());                 // 底 + 文字同组
  out.s4_spotlight = cur().classList.contains('spotlight');
  out.s4_otherOpacity = +opacity(el('s4-bg2')).toFixed(2);    // 0.34
  out.s4_hoverRule = /\.e-s4-bg1:hover\{[^}]*transform:translateY\(-2px\)/.test(css);
  out.s4_activeRule = /\.e-s4-bg1\.active\{[^}]*box-shadow/.test(css);
  out.s4_activeApplied = getComputedStyle(el('s4-bg1')).boxShadow.indexOf('rgb(34, 211, 238)') >= 0;
  click(el('s4-bg2')); await wait(80);                        // 换点卡片 B
  out.s4_activeAfterSecond = activeIds(cur());
  out.s4_prevCleared = !el('s4-bg1').classList.contains('active');
  click(el('s4-bg2')); await wait(80);                        // 再点 B → 取消
  out.s4_activeAfterCancel = activeIds(cur()).length;         // 0
  out.s4_spotlightOff = !cur().classList.contains('spotlight');

  // ── 6. s5：自动播放顺序覆盖（第 6 页，order=[3,1,2]）──
  dot(5); await wait(120);
  out.s5_index = idx();                                       // 6
  key('p'); await wait(80);
  out.s5_first = shownIds(cur());                             // step 3 先播
  await wait(2600);                                           // 2.5s
  out.s5_second = shownIds(cur());
  await wait(2100);                                           // 2.0s
  out.s5_third = shownIds(cur());
  await wait(3800);                                           // 2.0s + slideDelay 1.5s
  out.s5_playingAtEnd = !!doc.querySelector('[data-nav="play"]').classList.contains('playing');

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
             "--virtual-time-budget=30000", "--dump-dom", harness.as_uri()],
            capture_output=True, text=True, timeout=240,
        ).stdout
    finally:
        harness.unlink(missing_ok=True)
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))


S1_G1 = ["s1-b1", "s1-h1", "s1-s1"]
S2_G1 = ["s2-c1", "s2-l1", "s2-v1"]
S4_G1 = ["s4-bg1", "s4-tx1"]
S4_G2 = ["s4-bg2", "s4-tx2"]
S5_G3 = ["s5-b3", "s5-t3"]
S5_G1 = ["s5-b1", "s5-t1"]
S5_G2 = ["s5-b2", "s5-t2"]

CHECKS = [
    ("deck 共 6 页", "slideCount", 6),
    ("页序 s1,s2,s3,s6,s4,s5", "slideIds", ["s1", "s2", "s3", "s6", "s4", "s5"]),

    ("s1 stepEffect 依次 fade-up/fade/none/fade-up", "s1_stepEffect",
     ["fade-up", "fade", "none", "fade-up"]),
    ("s1 有 12 个步骤元素（4 组 × 3）", "s1_stepTotal", 12),
    ("reveal：起始 0 个 shown", "s1_shownAtStart", 0),
    ("reveal：→1 步只亮第 1 组（3 个）", "s1_shownAfter1", S1_G1),
    ("reveal：→1 步不翻页", "s1_indexAfter1", 1),
    ("reveal：当前组带 .step-current", "s1_stepCurrent", True),
    ("reveal：→4 步全部 12 个 shown", "s1_shownAfter4", 12),
    ("reveal：走完再 → 翻到第 2 页", "s1_afterDone", 2),

    ("s2 有 9 个步骤元素（3 卡 × 3）", "s2_steps", 9),
    ("focus：进入即 9 个全在场", "s2_shownAtStart", 9),
    ("focus：进入时 0 个 active", "s2_activeAtStart", 0),
    ("focus：→1 步高亮第 1 组（3 个）", "s2_activeAfter1", S2_G1),
    ("focus：→1 步其余 6 个淡化", "s2_dimmedAfter1", 6),
    ("focus：淡化到 .34", "s2_dimOpacity", 0.34),
    ("focus：页面带 .spotlight", "s2_spotlight", True),
    ("focus：→1 步不翻页", "s2_indexAfter1", 2),

    ("s3 #1 hover：位移 + 描边", "s3_h1_hover", True),
    ("s3 #2 hover：scale(1.03)", "s3_h2_hover", True),
    ("s3 #3 hover：外发光", "s3_h3_hover", True),
    ("s3 #4 hover：换底色", "s3_h4_hover", True),
    ("s3 文字 hover：变色 + 下划线", "s3_link_hover", True),
    ("s3 transition 220ms 落到 CSS", "s3_transition", True),

    ("s6 A：hoverGroup 3 个元素同组", "ha_hoverGroups", 3),
    ("s6 A：底带 data-hover-group=hc-a", "ha_hasGroupAttrOnBg", "hc-a"),
    ("s6 A：`:has()` 让文字 hover 也点亮底", "s3_hasHoverGroup", True),
    ("s6 A：`:has()` 让组内文字一起变色", "ha_bgHoverViaHas", True),
    ("s6 A：文字自己也有 hover 规则", "ha_textHoverRule", True),
    ("s6 B：文字 pointer-events = none", "hb_pointerEventsText", "none"),
    ("s6 B：卡片底仍接鼠标", "hb_pointerEventsBg", "auto"),
    ("s6 B：hover 规则落在卡片底上", "hb_bgHoverRule", True),
    ("s6 C：文字不分组", "hc_noGroupAttr", None),
    ("s6 C：只有卡片底有 hover 规则", "hc_cBgHoverRule", True),
    ("s6 C：文字没有 hover 规则", "hc_textNoHoverRule", False),

    ("s4 圆点跳到第 5 页", "s4_index", 5),
    ("s4 进入时不 spotlight", "s4_spotlightAtStart", False),
    ("s4 点卡片文字 → 底 + 文字一起 active", "s4_activeAfterClick", S4_G1),
    ("s4 其它卡片淡化到 .34", "s4_otherOpacity", 0.34),
    ("s4 点击后 spotlight 开", "s4_spotlight", True),
    ("s4 hover 规则（translateY -2px）", "s4_hoverRule", True),
    ("s4 active 规则（box-shadow）", "s4_activeRule", True),
    ("s4 active 真的生效（算出青色阴影）", "s4_activeApplied", True),
    ("s4 换点卡片 B → B 组 active", "s4_activeAfterSecond", S4_G2),
    ("s4 卡片 A 的 active 被清掉", "s4_prevCleared", True),
    ("s4 再点 B → 取消 active", "s4_activeAfterCancel", 0),
    ("s4 取消后 spotlight 关闭", "s4_spotlightOff", True),

    ("s5 圆点跳到第 6 页", "s5_index", 6),
    ("s5 order=[3,1,2]：先播 step 3", "s5_first", S5_G3),
    ("s5 2.5s 后接着播 step 1（累积 4 个）", "s5_second", sorted(S5_G3 + S5_G1)),
    ("s5 再 2.0s 后接着播 step 2（累积 6 个）", "s5_third", sorted(S5_G3 + S5_G1 + S5_G2)),
    ("s5 末页播完自动停", "s5_playingAtEnd", False),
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
        "# 点击顺序 + hover 效果检查报告（interact deck）\n",
        f"- 目标：`{rel(TARGET)}`（由 `bench/feature/interaction/interact.hppt.json` 导出）",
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

    report("report-interact.md").write_text("\n".join(lines) + "\n", encoding="utf-8")

    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<40} 期望={exp!r:<26} 实际={got!r}")
    print(f"\n{passed}/{len(CHECKS)} 通过 → bench/reports/report-interact.md")
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
