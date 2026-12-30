#!/usr/bin/env python3
"""基准对比：参考样例 HTML vs 我们的导出 HTML（同为 25 页、同结构）

做法：Chrome headless 打开「探针页」，把目标文件放进 iframe（同源 file://），
在 iframe 里读 DOM + 派发键盘/点击事件，把观测结果写回探针页，--dump-dom 抓出来。

用法: python3 bench/checks/compare.py
输出: bench/report.md + 控制台表格
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build, chrome, export_html, ref_html, rel, report  # noqa: E402
REFERENCE = ref_html()
OURS = export_html("bench.export.html")


PROBE_JS = r"""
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

  const txt = (sel) => { const e = doc.querySelector(sel); return e ? e.textContent.trim() : null; };
  const count = (sel) => doc.querySelectorAll(sel).length;

  // ── 自动播放（两边都是 autoStart，都有 0.8s 延迟 → 等 1.2s 再取样）──
  await new Promise((r) => setTimeout(r, 1200));
  out.playBtn = !!doc.querySelector('[data-nav="play"]');
  const playEl = doc.querySelector('[data-nav="play"]');
  out.playingAtStart = !!(playEl && (playEl.classList.contains('playing') || playEl.textContent.trim() === '⏸'));
  const key0 = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));
  key0('p');
  await new Promise((r) => setTimeout(r, 200));
  out.pausedAfterP = !!(playEl && !playEl.classList.contains('playing') && playEl.textContent.trim() === '▶');
  // 暂停后再等一会，页不应再动
  const idxAtPause = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active')) + 1;
  await new Promise((r) => setTimeout(r, 1500));
  const idxAfterWait = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active')) + 1;
  out.staysPutWhenPaused = idxAtPause === idxAfterWait;

  out.slides = count('.slide');
  out.types = [...doc.querySelectorAll('.slide')].map((s) => s.getAttribute('data-type')).join(',');
  out.dots = count('.dots i');
  out.counter = txt('.counter') || txt('#pg');
  out.hasProgress = !!doc.querySelector('.progress, #progress');
  // 量「已走部分」：参考是 .progress 本身，我们是 #progress 里的填充 <i>
  // （#progress 现在是整宽轨道，量它永远 100%，没有意义）
  out.progressWidth = (() => {
    const e = doc.querySelector('#progress i, .progress');
    if (!e) return null;
    const w = e.style.width || getComputedStyle(e).width;
    return w;
  })();
  out.navButtons = doc.querySelectorAll('[data-nav="prev"], [data-nav="next"]').length;
  out.outlineBtn = !!doc.querySelector('.outline-btn, #outline-btn');
  out.outlineEntries = count('#outline li') || count('.outline li');
  out.themeBtn = !!doc.querySelector('.theme-btn, #theme-btn');
  out.hint = !!doc.querySelector('.hint');
  out.activeIndex = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();

  const key = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));

  // 翻页：→ →
  const before = out.activeIndex;
  key('ArrowRight');
  await new Promise((r) => setTimeout(r, 60));
  key('ArrowRight');
  await new Promise((r) => setTimeout(r, 60));
  out.afterTwoRight = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();
  out.counterAfterNav = txt('.counter') || txt('#pg');
  out.expected = before + 2;

  // 目录：O 打开 / Esc 关闭
  key('o');
  await new Promise((r) => setTimeout(r, 60));
  out.outlineOpenByKey = !!doc.querySelector('#outline.open, .outline.open');
  key('Escape');
  await new Promise((r) => setTimeout(r, 60));
  out.outlineClosedByEsc = !doc.querySelector('#outline.open, .outline.open');

  // 主题：T
  const themeBefore = doc.documentElement.getAttribute('data-theme');
  key('t');
  await new Promise((r) => setTimeout(r, 60));
  const themeAfter = doc.documentElement.getAttribute('data-theme');
  out.themeToggle = themeBefore + ' → ' + themeAfter;
  out.themeToggled = themeBefore !== themeAfter;

  // Home/End
  key('End');
  await new Promise((r) => setTimeout(r, 60));
  out.afterEnd = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();
  key('Home');
  await new Promise((r) => setTimeout(r, 60));
  out.afterHome = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();

  // 圆点跳页：点第 7 个点
  const dot = doc.querySelectorAll('.dots i')[6];
  if (dot) {
    dot.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
    await new Promise((r) => setTimeout(r, 80));
    out.afterDotClick = (() => {
      const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
      return s >= 0 ? s + 1 : null;
    })();
  } else out.afterDotClick = null;

  // 目录条目跳页：点第 5 条
  const li = doc.querySelectorAll('#outline li, .outline li')[4];
  if (li) {
    li.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
    await new Promise((r) => setTimeout(r, 80));
    out.afterOutlineClick = (() => {
      const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
      return s >= 0 ? s + 1 : null;
    })();
  } else out.afterOutlineClick = null;

  // ── #12 点击分区：左 32% 回退，其余前进 ──
  key('Home');
  await new Promise((r) => setTimeout(r, 80));
  out.dbgAfterHome = (() => { const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active')); return s + 1; })();
  key('ArrowRight');
  await new Promise((r) => setTimeout(r, 80));
  out.dbgAfterRight = (() => { const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active')); return s + 1; })();
  const deck = doc.querySelector('.deck');
  const clickAt = (x) => deck.dispatchEvent(new win.MouseEvent('click', { bubbles: true, clientX: x, clientY: 300 }));
  clickAt(100);
  await new Promise((r) => setTimeout(r, 80));
  out.leftZoneBack = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();
  clickAt(1000);
  await new Promise((r) => setTimeout(r, 80));
  out.rightZoneNext = (() => {
    const s = [...doc.querySelectorAll('.slide')].findIndex((x) => x.classList.contains('on') || x.classList.contains('active'));
    return s >= 0 ? s + 1 : null;
  })();

  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"><style>body{margin:0}</style></head>
<body><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def probe(target: Path) -> dict:
    html = HARNESS % (json.dumps(target.as_uri()), PROBE_JS)
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False, encoding="utf-8") as f:
        f.write(html)
        harness = Path(f.name)
    try:
        dom = subprocess.run(
            [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
             "--virtual-time-budget=8000", "--dump-dom", harness.as_uri()],
            capture_output=True, text=True, timeout=120,
        ).stdout
    finally:
        harness.unlink(missing_ok=True)
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError(f"探针未产出结果（{target.name}）")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def main() -> int:
    ref = probe(REFERENCE)
    ours = probe(OURS)

    # 目录抽屉「只列章节页」（data-type="section"）是我们的有意差异：
    # 参考件列全部 25 页，我们只列 6 个章节页 → 这两条期望从 deck 里算出来
    deck_path = build("bench.hppt.json")
    deck_slides = json.loads(deck_path.read_text(encoding="utf-8"))["slides"]
    sections = [i + 1 for i, s in enumerate(deck_slides) if (s.get("type") or "").strip() == "section"]
    want_entries = len(sections) or len(deck_slides)
    want_outline_jump = sections[4] if len(sections) >= 5 else (sections[-1] if sections else 5)

    checks = [
        ("幻灯片数", "slides", "==", 25),
        ("页型构成", "types", "==", ref["types"]),
        ("圆点数", "dots", "==", ref["dots"]),
        ("计数器（初始）", "counter", "==", ref["counter"]),
        ("进度条存在", "hasProgress", "==", True),
        ("进度条宽度（初始）", "progressWidth", "==", ref["progressWidth"]),
        ("上一页/下一页按钮数", "navButtons", "==", ref["navButtons"]),
        ("目录按钮存在", "outlineBtn", "==", ref["outlineBtn"]),
        ("目录只列章节页（条目数）", "outlineEntries", "==", want_entries),
        ("主题按钮存在", "themeBtn", "==", ref["themeBtn"]),
        ("快捷键提示条存在", "hint", "==", ref["hint"]),
        ("→ → 翻页（+2）", "afterTwoRight", "==", ref["afterTwoRight"]),
        ("翻页后计数器", "counterAfterNav", "==", ref["counterAfterNav"]),
        ("O 打开目录", "outlineOpenByKey", "==", ref["outlineOpenByKey"]),
        ("Esc 关闭目录", "outlineClosedByEsc", "==", ref["outlineClosedByEsc"]),
        ("T 切换主题", "themeToggled", "==", ref["themeToggled"]),
        ("End 到最后一页", "afterEnd", "==", ref["afterEnd"]),
        ("Home 回第一页", "afterHome", "==", ref["afterHome"]),
        ("点圆点跳第 7 页", "afterDotClick", "==", ref["afterDotClick"]),
        (f"点目录第 5 条 → 第 {want_outline_jump} 页（第 5 个章节页）", "afterOutlineClick", "==", want_outline_jump),
        ("播放按钮存在", "playBtn", "==", ref["playBtn"]),
        ("autoStart：载入即播放", "playingAtStart", "==", ref["playingAtStart"]),
        ("P 键暂停", "pausedAfterP", "==", ref["pausedAfterP"]),
        ("暂停后不再前进", "staysPutWhenPaused", "==", ref["staysPutWhenPaused"]),
        ("左 32% 点击回退", "leftZoneBack", "==", ref["leftZoneBack"]),
        ("右区点击前进", "rightZoneNext", "==", ref["rightZoneNext"]),
    ]

    rows, passed = [], 0
    for label, key, op, expected in checks:
        got, exp = ours.get(key), expected
        ok = got == exp
        passed += ok
        rows.append((label, key, exp, got, ok))

    lines = []
    lines.append("# 基准对比报告（参考样例 vs 我们的导出）\n")
    lines.append(f"- 参考：`{REFERENCE}`")
    lines.append(f"- 我们：`{rel(OURS)}`（由 `bench/build/bench.hppt.json` 经 `hppt-export` 生成）\n")
    lines.append(f"## 结果：{passed} / {len(checks)} 项一致\n")
    lines.append("| 项 | 字段 | 参考 | 我们 | 一致 |")
    lines.append("| --- | --- | --- | --- | --- |")
    for label, key, exp, got, ok in rows:
        lines.append(f"| {label} | `{key}` | `{exp}` | `{got}` | {'✅' if ok else '❌'} |")

    lines.append("\n## 原始观测\n")
    lines.append("| 字段 | 参考 | 我们 |")
    lines.append("| --- | --- | --- |")
    for k in sorted(set(ref) | set(ours)):
        lines.append(f"| `{k}` | `{ref.get(k)}` | `{ours.get(k)}` |")

    report_path = report("report.md")
    report_path.write_text("\n".join(lines) + "\n", encoding="utf-8")

    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<20} 参考={exp!r:<12} 我们={got!r}")
    print(f"\n{passed}/{len(checks)} 项一致 → {rel(report_path)}")
    return 0 if passed == len(checks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
