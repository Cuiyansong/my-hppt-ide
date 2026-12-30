#!/usr/bin/env python3
"""S3 专项检查：autoplay（runPlain / runFocus / 时长 / 页间停顿 / 令牌 / 手动打断）

目标：bench/build/steps.export.html（autoplay: enabled, autoStart=false,
      defaultDuration=0.6, slideDelay=0.3, s2.focus=true）

用法: python3 bench/checks/check_autoplay.py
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
  await new Promise((r) => setTimeout(r, 300));
  const doc = frame.contentDocument;
  const win = frame.contentWindow;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const key = (k) => doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: k, bubbles: true }));

  const slides = () => [...doc.querySelectorAll('.slide')];
  const activeIdx = () => slides().findIndex((s) => s.classList.contains('active')) + 1;
  const cur = () => slides()[activeIdx() - 1];
  const steps = (s) => [...s.querySelectorAll('[data-step]')];
  const shownCount = (s) => steps(s).filter((e) => e.classList.contains('shown')).length;
  const activeCount = (s) => steps(s).filter((e) => e.classList.contains('active')).length;
  const playEl = () => doc.querySelector('[data-nav="play"]');
  const isPlaying = () => {
    const b = playEl();
    return !!(b && (b.classList.contains('playing') || b.textContent.trim() === '⏸'));
  };

  out.playBtn = !!playEl();
  out.playingAtLoad = isPlaying();
  await wait(1200);
  out.slideAfterIdle = activeIdx();          // 未按 P：仍停在第 1 页
  out.shownAfterIdle = shownCount(cur());    // 0

  // ── 开始播放 ──
  key('p');
  await wait(60);
  out.playingAfterP = isPlaying();
  // 按下 P 的瞬间就会亮第 1 组（不用等一个 duration）
  out.afterFirstStep = [activeIdx(), shownCount(cur())];   // [1, 2]

  // 每步 0.6s
  await wait(700);
  out.afterSecondStep = [activeIdx(), shownCount(cur())];  // [1, 4]
  await wait(700);
  out.afterThirdStep = [activeIdx(), shownCount(cur())];   // [1, 6]

  // 步骤走完还要再等一个 duration(0.6s) 才进入 slideDelay(0.3s) → 合计约 2.1s
  await wait(1000);
  out.advancedTo = activeIdx();                            // 2
  out.p2AllShown = shownCount(cur());                      // 6（focus 页进入即全部在场）
  out.p2Mode = cur().getAttribute('data-step-mode');

  // focus 轮播：0.6s 后应高亮 1 组
  await wait(900);
  out.p2ActiveAfterOne = activeCount(cur());               // 2
  out.p2StillOnP2 = activeIdx();                           // 2

  // ── 暂停：不再前进 ──
  key('p');
  await wait(60);
  out.playingAfterPause = isPlaying();                     // false
  const snap = [activeIdx(), activeCount(cur()), shownCount(cur())].join(',');
  await wait(2000);
  out.frozenWhilePaused = [activeIdx(), activeCount(cur()), shownCount(cur())].join(',') === snap;

  // ── 恢复：继续跑到底并停 ──
  key('p');
  await wait(60);
  out.playingAfterResume = isPlaying();                    // true
  await wait(600 * 4 + 300 + 1200);                        // 走完 focus 组 + 页间停顿
  out.finalSlide = activeIdx();                            // 3
  out.stoppedAtEnd = !isPlaying();                         // 到末页自动停

  // ── 手动翻页会打断自动播放 ──
  key('ArrowLeft');
  await wait(120);
  out.afterManualNav = [activeIdx(), isPlaying()];         // [2, false]

  // 再开一次，然后用圆点跳页 → 应停止
  key('p');
  await wait(120);
  const dot = doc.querySelectorAll('.dots i')[2];
  if (dot) {
    dot.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
    await wait(120);
  }
  out.afterDotJump = [activeIdx(), isPlaying()];           // [3, false]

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
             "--virtual-time-budget=40000", "--dump-dom", harness.as_uri()],
            capture_output=True, text=True, timeout=240,
        ).stdout
    finally:
        harness.unlink(missing_ok=True)
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))


CHECKS = [
    ("播放按钮存在", "playBtn", True),
    ("载入时不自动播放（autoStart=false）", "playingAtLoad", False),
    ("闲置 1.2s 仍停在第 1 页", "slideAfterIdle", 1),
    ("闲置时没有步骤被显示", "shownAfterIdle", 0),
    ("按 P 开始播放", "playingAfterP", True),
    ("按 P 立即亮第 1 组（2 个元素）", "afterFirstStep", [1, 2]),
    ("0.7s 后：亮第 2 组（4 个）", "afterSecondStep", [1, 4]),
    ("再 0.7s：亮第 3 组（6 个）", "afterThirdStep", [1, 6]),
    ("走完 + slideDelay → 自动翻到第 2 页", "advancedTo", 2),
    ("focus 页进入即全部在场", "p2AllShown", 6),
    ("第 2 页 step 模式为 focus", "p2Mode", "focus"),
    ("focus 轮播：高亮 1 组（2 个元素）", "p2ActiveAfterOne", 2),
    ("轮播时仍停在第 2 页", "p2StillOnP2", 2),
    ("再按 P 暂停", "playingAfterPause", False),
    ("暂停 2s 内完全不动", "frozenWhilePaused", True),
    ("再按 P 恢复播放", "playingAfterResume", True),
    ("跑到底：停在第 3 页", "finalSlide", 3),
    ("到末页自动停止", "stoppedAtEnd", True),
    ("手动 ← 打断播放并回到第 2 页", "afterManualNav", [2, False]),
    ("圆点跳页也停止播放", "afterDotJump", [3, False]),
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
        "# S3 检查报告（autoplay）\n",
        f"- 目标：`{rel(TARGET)}`（`bench/build/steps.hppt.json`：defaultDuration 0.6 / slideDelay 0.3 / s2.focus）",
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

    (report("report-autoplay.md")).write_text("\n".join(lines) + "\n", encoding="utf-8")
    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<32} 期望={exp!r:<12} 实际={got!r}")
    print(f"\n{passed}/{len(CHECKS)} 通过 → bench/reports/report-autoplay.md")
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
