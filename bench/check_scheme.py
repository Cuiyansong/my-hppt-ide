#!/usr/bin/env python3
"""外观方案（theme.schemes）检查

覆盖 P1（配色/字体/vars）+ P2（命名样式覆盖）：

  · 导出件里 `var SCHEMES` 列出全部可用方案，`T` 键能在它们之间循环
  · 切到每个方案后 `html[data-theme]`、`:root` 变量解析成该方案的值（--bg/--fg/--accent/--muted）
  · 方案里的 `styles` 覆盖生效（科技蓝白：标题由渐变变纯色、卡片圆角 6px 且无毛玻璃）
  · 载入时默认方案 = `theme.mode`

用法: python3 bench/check_scheme.py
"""
import json
import re
import subprocess
from pathlib import Path

from common import EXPORT_BIN, HERE, chrome

DECK = HERE / "reference.hppt.json"

PROBE = r"""
(function () {
  var out = {};
  var frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:0;top:0;width:1280px;height:720px;border:0';
  frame.src = TARGET;
  document.body.style.margin = '0';
  document.body.appendChild(frame);
  frame.onload = function () {
    setTimeout(function () {
      var doc = frame.contentDocument, win = frame.contentWindow;
      var root = doc.documentElement;
      out.schemes = (win.__schemes || []).slice();
      out.loadTheme = root.dataset.theme;

      var read = function () {
        var cs = win.getComputedStyle(root);
        var stage = doc.querySelector('.stage') || doc.body;
        // 渐变文字的画布在内层 span（`.c-h1-grad > .tx > span`）上，量它才准
        var h1 = doc.querySelector('.c-h1-grad > .tx > span') || doc.querySelector('.c-h1-grad');
        var card = doc.querySelector('.c-card');
        var g = function (el, p) { return el ? win.getComputedStyle(el).getPropertyValue(p) : null; };
        return {
          bg: cs.getPropertyValue('--bg').trim(),
          fg: cs.getPropertyValue('--fg').trim(),
          accent: cs.getPropertyValue('--accent').trim(),
          muted: cs.getPropertyValue('--muted').trim(),
          fontBody: cs.getPropertyValue('--font-body').trim(),
          stageBg: g(stage, 'background-color'),
          h1color: g(h1, 'color'),
          h1bg: g(h1, 'background-image'),
          cardRadius: card ? win.getComputedStyle(card).borderTopLeftRadius : null,
          cardBlur: g(card, 'backdrop-filter')
        };
      };

      out.byScheme = {};
      out.schemes.forEach(function (id) {
        root.dataset.theme = id;
        out.byScheme[id] = read();
      });

      // T 键循环一圈
      root.dataset.theme = out.schemes[0];
      var seen = [];
      for (var k = 0; k < out.schemes.length; k++) {
        seen.push(root.dataset.theme);
        doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: 't', bubbles: true }));
      }
      seen.push(root.dataset.theme);
      out.cycle = seen;

      var pre = document.createElement('pre');
      pre.id = 'probe-result';
      pre.textContent = JSON.stringify(out);
      document.body.appendChild(pre);
    }, 500);
  };
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""

# 期望值（与 model.rs 里内置方案的定义一致）
EXPECT = {
    "dark": {"bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd"},
    "light": {"bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078"},
    "jbf-blue": {"bg": "#FFFFFF", "fg": "#0A308F", "accent": "#3660DE", "muted": "#595959"},
    "jbf-dark": {"bg": "#06122E", "fg": "#E8F0FF", "accent": "#4C8DFF", "muted": "#93A4C4"},
}


def export() -> Path:
    out = HERE / "reference.export.html"
    r = subprocess.run([str(EXPORT_BIN), str(DECK), str(out)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out


def main() -> int:
    html = export()
    hp = HERE / "harness-scheme.html"
    hp.write_text(HARNESS % (json.dumps(html.resolve().as_uri() + "#1"), PROBE), encoding="utf-8")
    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         "--window-size=1280,720", "--virtual-time-budget=9000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针无结果")
    import html as H
    o = json.loads(H.unescape(m.group(1)))

    rows = []

    def check(name, got, want):
        ok = got == want
        print(f"  {'✅' if ok else '❌'} {name:38s} 期望={want!s:22s} 实际={got}")
        rows.append((name, ok))

    print(f"\n① 方案清单与切换")
    check("方案列表", o["schemes"], ["dark", "light", "jbf-blue", "jbf-dark"])
    check("载入时的 data-theme（= theme.mode）", o["loadTheme"], "dark")
    check("T 键循环一圈", o["cycle"], o["schemes"] + [o["schemes"][0]])

    print("\n② 每套方案的变量（P1）")
    for sid, exp in EXPECT.items():
        got = o["byScheme"].get(sid, {})
        for key in ("bg", "fg", "accent", "muted"):
            check(f"{sid}.{key}", got.get(key), exp[key])

    print("\n③ 命名样式覆盖（P2）")
    jb = o["byScheme"].get("jbf-blue", {})
    check("科技蓝白：标题背景被覆盖成 none", jb.get("h1bg"), "none")
    check("科技蓝白：标题颜色 = 深蓝", jb.get("h1color"), "rgb(10, 48, 143)")
    check("科技蓝白：卡片圆角 6px", jb.get("cardRadius"), "6px")
    check("科技蓝白：卡片去毛玻璃", jb.get("cardBlur"), "none")
    check("科技蓝白：正文字体含 Microsoft YaHei", "Microsoft YaHei" in (jb.get("fontBody") or ""), True)
    dk = o["byScheme"].get("dark", {})
    check("暗色：标题仍是渐变", (dk.get("h1bg") or "none") != "none", True)

    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/report-scheme.md")
    (HERE / "report-scheme.md").write_text(
        "# 外观方案（配色 + 样式覆盖）检查\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows),
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
