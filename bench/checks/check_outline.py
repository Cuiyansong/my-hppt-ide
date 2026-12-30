#!/usr/bin/env python3
"""导出 HTML 的「目录面板」检查

校验每一条：
  · 条目多于视口时，滚动发生在 #outline 面板内部（overflow-y:auto，scrollHeight > clientHeight）
  · 网页整体不出现滚动条（html/body 的 scrollWidth/Height == 视口），开/关目录都成立
  · 目录只列**章节页**（`data-type="section"`）：条目数 == 章节页数（没有章节页时才退回全部页）
  · 条目前的编号 = **章节顺序号**（01 / 02 …），不是页码；退回列全部页时才用页码
  · 面板滚到底能看到最后一项（条目多到需要滚时）
  · 打开目录时当前页自动滚进视野（高亮的是「当前页所在章节」）

用法: python3 bench/checks/check_outline.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, report  # noqa: E402

DECK = build("reference.hppt.json")
BIG = build("outline-big.hppt.json")      # 60 页，用来看「条目很多」时的表现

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
  const doc = frame.contentDocument, win = frame.contentWindow;
  const ol = doc.getElementById('outline');
  out.vp = [win.innerWidth, win.innerHeight];
  out.items = doc.querySelectorAll('#outline li').length;
  // 每项编号（`b` 里的文字）：有章节页时是章节顺序号 01/02…，不是页码
  out.nums = [].map.call(doc.querySelectorAll('#outline li b'), (b) => b.textContent.trim());

  // ① 目录关闭时：网页整体不滚
  out.docScrollClosed = [doc.documentElement.scrollWidth, doc.documentElement.scrollHeight];

  // ② 打开目录（点左下角 ☰ 目录）
  doc.getElementById('outline-btn').click();
  await new Promise((r) => setTimeout(r, 250));
  out.overflowY = win.getComputedStyle(ol).overflowY;
  out.client = [ol.clientWidth, ol.clientHeight];
  out.scroll = [ol.scrollWidth, ol.scrollHeight];
  out.docScrollOpen = [doc.documentElement.scrollWidth, doc.documentElement.scrollHeight];

  // ③ 当前页是否已滚进视野（openOutline 会 scrollIntoView）
  const on = ol.querySelector('li.on');
  if (on) {
    const a = on.getBoundingClientRect(), b = ol.getBoundingClientRect();
    out.activeVisible = a.top >= b.top - 1 && a.bottom <= b.bottom + 1;
  }

  // ④ 滚到底 → 最后一项可见
  ol.scrollTop = ol.scrollHeight;
  await new Promise((r) => setTimeout(r, 200));
  const items = ol.querySelectorAll('li');
  const last = items[items.length - 1].getBoundingClientRect();
  const box = ol.getBoundingClientRect();
  out.lastVisible = last.top >= box.top - 1 && last.bottom <= box.bottom + 1;
  out.reachedBottom = ol.scrollTop > 0;

  // ⑤ 面板滚了以后，网页整体还是没滚
  out.docScrollAfter = [doc.documentElement.scrollWidth, doc.documentElement.scrollHeight];

  const pre = doc.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""

HARNESS = """<!doctype html><html><head><meta charset="utf-8"></head>
<body style="margin:0"><script>const TARGET = %s;</script><script>%s</script></body></html>"""


def build_big_deck() -> Path:
    """把 25 页复制成 60 页（元素 id 加后缀保证唯一）"""
    src = json.loads(DECK.read_text(encoding="utf-8"))
    slides = []
    need = 60
    k = 0
    while len(slides) < need:
        for s in src["slides"]:
            if len(slides) >= need:
                break
            c = json.loads(json.dumps(s))
            suf = f"-c{k}"
            c["id"] = c["id"] + suf
            c["name"] = f"{s.get('name') or ''} #{len(slides) + 1}"
            for el in c["elements"]:
                el["id"] = el["id"] + suf
                # 目录检查只关心条目数量：去掉跨页引用（goto / 折叠目标 / 聚焦组）
                for k2 in ("action", "foldable", "focusGroup", "actionEffect"):
                    el.pop(k2, None)
            slides.append(c)
        k += 1
    src["slides"] = slides
    BIG.write_text(json.dumps(src, ensure_ascii=False, indent=1), encoding="utf-8")
    return BIG


def export(deck: Path, out: Path) -> Path:
    r = subprocess.run([str(EXPORT_BIN), str(deck), str(out)],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out


def probe(html: Path, w: int, h: int, slide: int) -> dict:
    harness = HARNESS % (json.dumps(html.as_uri() + f"#{slide}"), PROBE)
    hp = html.parent / f"harness-outline-{w}x{h}.html"
    hp.write_text(harness, encoding="utf-8")
    dom = subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
         f"--window-size={w},{h}", "--virtual-time-budget=8000", "--dump-dom", hp.as_uri()],
        capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError(f"探针无结果 {w}x{h}")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def check(name: str, got, want) -> bool:
    ok = got == want
    print(f"  {'✅' if ok else '❌'} {name:36s} 期望={want!s:18s} 实际={got}")
    return ok


def section_count(deck: Path) -> int:
    """目录里应有的条目数：章节页数（`type == "section"`）；没有章节页时退回全部页"""
    d = json.loads(deck.read_text(encoding="utf-8"))
    n = sum(1 for s in d["slides"] if (s.get("type") or "").strip() == "section")
    return n or len(d["slides"])


def run(deck: Path, label: str, vp, slide: int, need_scroll: bool = True) -> list:
    html = export(deck, deck.with_name(deck.stem + ".export.html"))
    p = probe(html, vp[0], vp[1], slide)
    want_items = section_count(deck)
    rows = []
    print(f"\n{label}（视口 {vp[0]}×{vp[1]}，第 {slide} 页，共 {p['items']} 项 / 章节 {want_items} 项）")
    sec_nums = [f"{i + 1:02d}" for i in range(want_items)]
    d = json.loads(deck.read_text(encoding="utf-8"))
    has_sections = any((s.get("type") or "").strip() == "section" for s in d["slides"])
    want_nums = sec_nums if has_sections else [str(i + 1) for i in range(want_items)]
    cases = [
        ("目录只列章节页", p["items"], want_items),
        ("编号 = 章节顺序号（不是页码）", p["nums"], want_nums),
        ("网页不滚（目录关）", p["docScrollClosed"], p["vp"]),
        ("面板 overflow-y", p["overflowY"], "auto"),
        ("网页不滚（目录开）", p["docScrollOpen"], p["vp"]),
        ("当前页已滚进视野", p.get("activeVisible"), True),
        ("最后一项可见", p["lastVisible"], True),
        ("滚完网页仍不滚", p["docScrollAfter"], p["vp"]),
    ]
    if need_scroll:
        cases.insert(2, ("面板内容超出视口（需要滚）", p["scroll"][1] > p["client"][1], True))
        cases.insert(6, ("面板滚到底", p["reachedBottom"], True))
    for name, got, want in cases:
        rows.append((f"{label} · {name}", check(name, got, want)))
    return rows


def main():
    rows = []
    # 25 页参考件：6 个章节页 → 目录 6 项（条目少，不需要滚）
    rows += run(DECK, "25 页（6 章节）", (1280, 720), 19, need_scroll=False)
    # 60 页副本：章节更多 → 目录需要滚动
    rows += run(build_big_deck(), "60 页（多章节）", (1280, 720), 45)
    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-outline.md")
    (report("report-outline.md")).write_text(
        "# 目录面板滚动检查\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "条目多于视口时，滚动发生在 `#outline` 面板内部，`html/body` 不出现滚动条。\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows),
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    main()
