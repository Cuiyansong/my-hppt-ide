#!/usr/bin/env python3
"""目录页（第 3 页）的 action=goto 跳转检查

对每个目录条目：点它 → 落点页应当是**同名的 section 页**，且计数器显示落点页码。

这条检查是为了抓一个真实 bug：参考 HTML 的 `data-goto` 是 **0 基页下标**
（`show(parseInt(goto, 10))`），我们的模型用 slide id（`s1`…`s25`，1 基）。
提取脚本曾直接 `f"s{goto}"`，导致 6 个条目全部偏一页（点「02 核心机制」落到第 6 页「差异化定位」）。

用法: python3 bench/checks/check_goto.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, export_html, report  # noqa: E402

DECK = build("reference.hppt.json")
DECK_JSON = json.loads(DECK.read_text(encoding="utf-8"))  # 目录只列章节页：用它算第 N 个章节是哪一页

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
      var slides = [].slice.call(doc.querySelectorAll('.slide'));
      var cur = function () {
        return slides.findIndex(function (s) {
          return s.classList.contains('active') || s.classList.contains('on');
        });
      };
      var tocIdx = slides.findIndex(function (s) { return s.getAttribute('data-type') === 'toc'; });
      out.tocPage = tocIdx + 1;
      var toc = slides[tocIdx];
      // 每个条目取「文字」和它的跳转元素（shape + 数字 + 文本三个元素共享同一个 data-goto）
      var seen = {}, cases = [];
      [].slice.call(toc.querySelectorAll('[data-action="goto"]')).forEach(function (a) {
        var id = a.getAttribute('data-goto');
        if (id in seen) return;
        seen[id] = 1;
        // 同组里最长的那段文字就是条目名（如「认识 Pi」）
        var label = '';
        [].slice.call(toc.querySelectorAll('[data-action="goto"]')).forEach(function (b) {
          if (b.getAttribute('data-goto') === id && b.textContent.trim().length > label.length) {
            label = b.textContent.trim();
          }
        });
        a.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
        var k = cur();
        cases.push({
          goto: id,
          label: label,
          landed: k + 1,
          title: slides[k].getAttribute('data-title'),
          type: slides[k].getAttribute('data-type'),
          pg: (doc.getElementById('pg') || {}).textContent || ''
        });
      });
      out.cases = cases;

      // 目录抽屉（O 键）只列章节页：点第 3 项 → 应落在第 3 个章节页
      doc.dispatchEvent(new win.KeyboardEvent('keydown', { key: 'o', bubbles: true }));
      setTimeout(function () {
        var li = doc.querySelectorAll('#outline li, .outline li')[2];
        var res = null;
        if (li) {
          li.dispatchEvent(new win.MouseEvent('click', { bubbles: true }));
          res = cur() + 1;
        }
        out.outlineJump = res;
        var pre = document.createElement('pre');
        pre.id = 'probe-result';
        pre.textContent = JSON.stringify(out);
        document.body.appendChild(pre);
      }, 250);
    }, 400);
  };
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def export() -> Path:
    out = export_html("reference.export.html")
    r = subprocess.run([str(EXPORT_BIN), str(DECK), str(out)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out


def main() -> int:
    html = export()
    url = html.resolve().as_uri() + "#3"
    hp = build("harness-goto.html")
    hp.write_text(HARNESS % (json.dumps(url), PROBE), encoding="utf-8")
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
    print(f"目录页 = 第 {o['tocPage']} 页，条目 {len(o['cases'])} 个")
    for c in o["cases"]:
        ok_name = c["title"] == c["label"].strip()
        ok_type = c["type"] == "section"
        ok_pg = c["pg"].strip().startswith(f"{c['landed']} ")
        ok = ok_name and ok_type and ok_pg
        print(f"  {'✅' if ok else '❌'} {c['label']:8s} goto={c['goto']:4s} → 第 {c['landed']} 页"
              f" 「{c['title']}」({c['type']}) 计数器={c['pg']!r}")
        rows.append((f"目录「{c['label']}」跳到同名页", ok))
    # 目录只列章节页：第 3 项 = 第 3 个 section 页（从 deck 里算出来，不写死）
    sections = [i + 1 for i, s in enumerate(DECK_JSON["slides"]) if (s.get("type") or "").strip() == "section"]
    want_jump = sections[2] if len(sections) >= 3 else 3
    ok_outline = o.get("outlineJump") == want_jump
    print(f"  {'✅' if ok_outline else '❌'} 目录抽屉点第 3 项（第 3 个章节页）→ 第 {o.get('outlineJump')} 页（应为 {want_jump}）")
    rows.append((f"目录抽屉只列章节页、点第 3 项落在第 {want_jump} 页", ok_outline))

    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-goto.md")
    (report("report-goto.md")).write_text(
        "# 目录页 goto 跳转检查\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows),
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
