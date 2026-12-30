#!/usr/bin/env python3
"""外观方案（theme.schemes）检查

覆盖 P1（配色/字体/vars）+ P2（命名样式覆盖）：

  · 导出件里 `var SCHEMES` 列出全部可用方案，`T` 键能在它们之间循环
  · 切到每个方案后 `html[data-theme]`、`:root` 变量解析成该方案的值（--bg/--fg/--accent/--muted）
  · 方案里的 `styles` 覆盖生效（科技蓝白：标题由渐变变纯色、卡片圆角 6px 且无毛玻璃）
  · 载入时默认方案 = `theme.mode`
  · 亮色是一套独立的完整盘（base.light）：deck 不写 `theme.light` 也能切出正常的浅色
  · 4 套主题都带 design 约束（设计原则 / 配色原则 / PPT 设计规范），并嵌进导出件 `#theme-design`

用法: python3 bench/checks/check_scheme.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, export_html, report  # noqa: E402

DECK = build("reference.hppt.json")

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
        // 渐变文字的画布在内层 span（`.c-h1-grad > .tx > span`）上，量它才准；
        // 同时量「元素本身」——渐变不该铺在元素背景上
        var h1 = doc.querySelector('.c-h1-grad > .tx > span') || doc.querySelector('.c-h1-grad');
        var h1el = doc.querySelector('.c-h1-grad') || doc.querySelector('.c-h1');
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
          h1elBg: g(h1el, 'background-image'),
          h1elBgColor: g(h1el, 'background-color'),
          h1clip: g(h1, '-webkit-background-clip') || g(h1, 'background-clip'),
          h1colorFill: g(h1, '-webkit-text-fill-color'),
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


def main() -> int:
    html = export()
    hp = build("harness-scheme.html")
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

    print("\n④ 亮色是独立完整的一盘（base.light）")
    # 去掉 theme.light 再导出一份：亮色块仍必须是完整的 4 色 + 6 变量
    bare = build("harness-scheme-nolight.hppt.json")
    d = json.loads(DECK.read_text(encoding="utf-8"))
    d.get("theme", {}).pop("light", None)
    bare.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
    bare_html = bare.with_suffix(".export.html")
    r = subprocess.run([str(EXPORT_BIN), str(bare), str(bare_html)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    css = bare_html.read_text(encoding="utf-8")
    m = re.search(r'html\[data-theme="light"\]\{([^}]*)\}', css)
    block = m.group(1) if m else ""
    check("无 theme.light 时仍输出亮色块", bool(block), True)
    check("亮色块含 base.light 的 4 色",
          all(f"--{k}:" in block for k in ("bg", "fg", "accent", "muted")), True)
    # 6 个变量要么在亮色块里（base.light 兜底），要么 deck 自己在 :root 里定义过（同名优先）
    root_blocks = "".join(re.findall(r":root\{([^}]*)\}", css))
    check("亮色的 6 变量都有来源（亮色块或 :root）",
          all(f"--{k}:" in block or f"--{k}:" in root_blocks
              for k in ("card", "line", "hl-bg", "hl-line", "scrim", "violet")), True)
    check("亮色的 --bg = base.light.bg", "--bg:#f5f8fd;" in block, True)

    print("\n⑥ 主标题渐变：是「文字渐变」，不是「元素背景渐变」")
    dk_grad = o["byScheme"].get("dark", {})
    check("dark：渐变铺在内层 span 上", (dk_grad.get("h1bg") or "").startswith("linear-gradient"), True)
    check("dark：span 用 background-clip:text", dk_grad.get("h1clip"), "text")
    check("dark：span 文字填充透明（由渐变显色）", dk_grad.get("h1colorFill"), "rgba(0, 0, 0, 0)")
    check("dark：元素本身没有背景图（不是元素背景渐变）", dk_grad.get("h1elBg"), "none")
    check("dark：元素本身背景色透明", dk_grad.get("h1elBgColor"), "rgba(0, 0, 0, 0)")
    jb_grad = o["byScheme"].get("jbf-blue", {})
    check("jbf-blue：纯色标题，span 也没有渐变", jb_grad.get("h1bg"), "none")
    check("jbf-blue：文字填充=纯色（非透明）", jb_grad.get("h1colorFill"), "rgb(10, 48, 143)")
    # 渐变类来自「内置 h1-grad」（deck 没在 styles 里定义它）时，纯色方案也必须压得住渐变：
    # 去掉 deck.styles["h1-grad"] 再导出一份，检查 jbf-blue 的 span 级覆盖规则还在
    plain = build("harness-scheme-nograd.hppt.json")
    d2 = json.loads(DECK.read_text(encoding="utf-8"))
    d2.get("styles", {}).pop("h1-grad", None)
    plain.write_text(json.dumps(d2, ensure_ascii=False), encoding="utf-8")
    plain_html = plain.with_suffix(".export.html")
    r = subprocess.run([str(EXPORT_BIN), str(plain), str(plain_html)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    pcss = plain_html.read_text(encoding="utf-8")
    check("deck 不写 h1-grad 时内置渐变类仍生效（span 规则存在）",
          ".c-h1-grad > .tx > span{background:linear-gradient(" in pcss, True)
    check("纯色方案在 span 级压住内置渐变（jbf-blue 覆盖规则带 > .tx > span）",
          'html[data-theme="jbf-blue"] .c-h1-grad > .tx > span{' in pcss, True)

    print("\n⑤ 设计约束（design：设计原则 / 配色原则 / PPT 设计规范）")
    m = re.search(r'<script type="application/json" id="theme-design">(.*?)</script>', css, re.S)
    designs = json.loads(m.group(1)) if m else {}
    check("导出件嵌了 #theme-design 且含 4 套主题",
          sorted(designs), ["dark", "jbf-blue", "jbf-dark", "light"])
    for sid in ("dark", "light", "jbf-blue", "jbf-dark"):
        g = designs.get(sid, {})
        col, spec = g.get("color", {}), g.get("spec", {})
        check(f"{sid}: 设计原则 ≥3 条", len(g.get("principles", [])) >= 3, True)
        check(f"{sid}: 配色原则 ≥3 条 + 图表 6 色",
              len(col.get("principles", [])) >= 3 and len(col.get("chart", [])) == 6, True)
        check(f"{sid}: 规范齐（画布/标题/正文/圆角/间距/禁用项）",
              all([spec.get("canvas"), spec.get("title"), spec.get("body"),
                   spec.get("radius"), spec.get("spacing"), spec.get("avoid")]), True)
    check("各套约束确实不同（只有 jbf-blue 是纯色标题；蓝白无投影）",
          [designs.get(s, {}).get("spec", {}).get("title", {}).get("style")
           for s in ("dark", "light", "jbf-blue", "jbf-dark")], ["grad", "grad", "solid", "grad"])
    check("light 的首页/尾页主标题也是渐变",
          [designs.get("light", {}).get("spec", {}).get("pages", {}).get(k, {}).get("titleStyle")
           for k in ("cover", "closing")], ["grad", "grad"])
    check("jbf-blue 的首页/尾页主标题仍是纯色",
          [designs.get("jbf-blue", {}).get("spec", {}).get("pages", {}).get(k, {}).get("titleStyle")
           for k in ("cover", "closing")], ["solid", "solid"])

    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-scheme.md")
    (report("report-scheme.md")).write_text(
        "# 外观方案（配色 + 样式覆盖）检查\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows),
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
