#!/usr/bin/env python3
"""S4 专项检查：theme.mode / theme.remember / 首屏防闪

做法：从 bench/build/steps.hppt.json 生成两个变体（都 mode=light）
  A: remember=true   → 切主题后写入 localStorage，重新打开应恢复
  B: remember=false  → 切主题不写 localStorage，重新打开回到 mode

用法: python3 bench/checks/check_theme.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, report  # noqa: E402


PROBE = r"""
(async function () {
  const out = {};
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));

  async function load(url) {
    // 先清掉上一个 iframe，保证是“重新打开”
    document.querySelectorAll('iframe').forEach((f) => f.remove());
    const f = document.createElement('iframe');
    f.style.cssText = 'position:fixed;left:-9999px;width:1200px;height:700px;border:0';
    f.src = url;
    document.body.appendChild(f);
    await new Promise((r) => { f.onload = r; });
    await wait(250);
    return f.contentDocument;
  }

  // ── A: remember = true ──
  try { localStorage.removeItem('hppt-theme'); } catch (e) {}
  let doc = await load(TARGET_A);
  out.a_themeAtLoad = doc.documentElement.dataset.theme;
  out.a_bgAtLoad = getComputedStyle(doc.documentElement).getPropertyValue('--bg').trim();
  // chrome 元素（页码胶囊）的实际背景色：证明 chrome 跟随主题（用内容变量 --card）
  out.a_chromeBgAtLoad = getComputedStyle(doc.getElementById('pg')).backgroundColor;
  out.a_storedAtLoad = (() => { try { return localStorage.getItem('hppt-theme'); } catch (e) { return 'ERR'; } })();

  // 切方案：按 T（现在会在全部方案间循环，不再只是 dark↔light）
  const schemes = () => (doc.defaultView.__schemes || ['dark', 'light']).slice();
  const nextOf = (cur) => { const l = schemes(); return l[(l.indexOf(cur) + 1) % l.length]; };
  out.schemes = schemes();
  const beforeT = doc.documentElement.dataset.theme;
  out.a_nextExpected = nextOf(beforeT);
  doc.dispatchEvent(new doc.defaultView.KeyboardEvent('keydown', { key: 't', bubbles: true }));
  await wait(80);
  out.a_themeAfterT = doc.documentElement.dataset.theme;
  out.a_storedAfterT = (() => { try { return localStorage.getItem('hppt-theme'); } catch (e) { return 'ERR'; } })();
  out.a_btnAfterT = (doc.querySelector('#theme-btn') || {}).textContent;

  // 重新打开（同一浏览器上下文）
  doc = await load(TARGET_A);
  out.a_themeOnReload = doc.documentElement.dataset.theme;
  out.a_bgOnReload = getComputedStyle(doc.documentElement).getPropertyValue('--bg').trim();

  // 再按一次 T → 继续循环到下一个
  const prevT = doc.documentElement.dataset.theme;
  out.a_backExpected = nextOf(prevT);
  doc.dispatchEvent(new doc.defaultView.KeyboardEvent('keydown', { key: 't', bubbles: true }));
  await wait(80);
  out.a_themeBack = doc.documentElement.dataset.theme;
  out.a_storedBack = (() => { try { return localStorage.getItem('hppt-theme'); } catch (e) { return 'ERR'; } })();

  // ── B: remember = false ──
  try { localStorage.removeItem('hppt-theme'); } catch (e) {}
  doc = await load(TARGET_B);
  out.b_themeAtLoad = doc.documentElement.dataset.theme;
  out.b_nextExpected = nextOf(doc.documentElement.dataset.theme);
  doc.dispatchEvent(new doc.defaultView.KeyboardEvent('keydown', { key: 't', bubbles: true }));
  await wait(80);
  out.b_themeAfterT = doc.documentElement.dataset.theme;
  out.b_storedAfterT = (() => { try { return localStorage.getItem('hppt-theme'); } catch (e) { return 'ERR'; } })();

  doc = await load(TARGET_B);
  out.b_themeOnReload = doc.documentElement.dataset.theme;

  // ── head 里应有防闪脚本（在 <head> 内、且早于 </head>）──
  const html = await (await fetch(TARGET_A)).text();
  const head = html.slice(0, html.indexOf('</head>'));
  out.bootScriptInHead = /<script>[\s\S]*hppt-theme[\s\S]*<\/script>/.test(head);
  out.htmlHasDataTheme = /<html[^>]*data-theme="light"/.test(html);

  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"><style>body{margin:0}</style></head>
<body><script>const TARGET_A = %s; const TARGET_B = %s;</script><script>%s</script></body></html>"""


def export(variant: dict, out_html: Path) -> Path:
    src = out_html.with_suffix(".json")
    src.write_text(json.dumps(variant, ensure_ascii=False, indent=2), encoding="utf-8")
    r = subprocess.run([str(EXPORT_BIN), str(src), str(out_html)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"导出失败：{r.stderr.strip()}")
    return out_html


def main() -> int:
    base = json.loads((build("steps.hppt.json")).read_text(encoding="utf-8"))

    a = json.loads(json.dumps(base))
    a["theme"]["mode"] = "light"
    a["theme"]["remember"] = True
    a_html = export(a, Path(tempfile.mkdtemp()) / "theme-a.html")

    b = json.loads(json.dumps(base))
    b["theme"]["mode"] = "light"
    b["theme"]["remember"] = False
    b_html = export(b, Path(tempfile.mkdtemp()) / "theme-b.html")

    harness_html = HARNESS % (json.dumps(a_html.as_uri()), json.dumps(b_html.as_uri()), PROBE)
    hp = Path(tempfile.mkdtemp()) / "harness.html"
    hp.write_text(harness_html, encoding="utf-8")

    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--virtual-time-budget=20000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180,
    ).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    o = json.loads(H.unescape(m.group(1)))

    checks = [
        ("A: 载入即 mode=light", "a_themeAtLoad", "light"),
        ("A: light 的 --bg 生效", "a_bgAtLoad", "#f5f8fd"),
        ("A: chrome 背景跟随 light", "a_chromeBgAtLoad", "rgba(255, 255, 255, 0.88)"),
        ("A: 载入时未写 localStorage", "a_storedAtLoad", None),
        ("A: 按 T 切到下一个方案", "a_themeAfterT", "@a_nextExpected"),
        ("A: 切换后写入 localStorage", "a_storedAfterT", "@a_nextExpected"),
        ("A: 按钮图标跟随（切换后不是旧图标）", "a_btnChanged", True),
        ("A: 重新打开 → 记住切过的方案", "a_themeOnReload", "@a_nextExpected"),
        ("A: 重新打开 → --bg 跟着方案走", "a_bgChangedFromDark", True),
        ("A: 再按 T 继续循环", "a_themeBack", "@a_backExpected"),
        ("A: 再写回 localStorage", "a_storedBack", "@a_backExpected"),
        ("B: 载入 mode=light", "b_themeAtLoad", "light"),
        ("B: 按 T 切到下一个方案", "b_themeAfterT", "@b_nextExpected"),
        ("B: remember=false 不写 localStorage", "b_storedAfterT", None),
        ("B: 重新打开回到 mode=light", "b_themeOnReload", "light"),
        ("head 内有防闪脚本", "bootScriptInHead", True),
        ("<html> 带 data-theme", "htmlHasDataTheme", True),
    ]

    # 衍生观测：按钮图标是否跟着变、--bg 是否离开 dark 值
    o["a_btnChanged"] = o.get("a_btnAfterT") != "☀"
    o["a_bgChangedFromDark"] = o.get("a_bgOnReload") not in ("#05080f", "")

    rows, passed = [], 0
    for label, key, exp in checks:
        got = o.get(key)
        want = o.get(exp[1:]) if isinstance(exp, str) and exp.startswith("@") else exp
        exp = want
        ok = got == exp
        passed += ok
        rows.append((label, key, exp, got, ok))

    lines = [
        "# S4 检查报告（theme.mode / remember / 首屏防闪）\n",
        "- 变体 A：`mode=light, remember=true`；变体 B：`mode=light, remember=false`（都基于 steps deck）",
        f"## 结果：{passed} / {len(checks)} 通过\n",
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
    (report("report-theme.md")).write_text("\n".join(lines) + "\n", encoding="utf-8")

    for label, key, exp, got, ok in rows:
        print(f"{'✅' if ok else '❌'} {label:<30} 期望={exp!r:<26} 实际={got!r}")
    print(f"\n{passed}/{len(checks)} 通过 → bench/reports/report-theme.md")
    return 0 if passed == len(checks) else 1


if __name__ == "__main__":
    raise SystemExit(main())
