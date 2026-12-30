#!/usr/bin/env python3
"""逐页对比：参考样例 vs 我们的还原（bench/build/reference.export.html）

对 25 页逐页做三件事：
  1. 文本覆盖率：参考页里每个文本块（标题/lead/卡片/表格/note/目录）是否出现在我们页面
  2. 视觉差异：1280×720 截图逐像素比较（差异像素占比 + 平均亮度差）
  3. 产出并排对照图（bench/build/pages/pNN-ref.png / pNN-ours.png / pNN-side.png）

用法: python3 bench/checks/compare_pages.py
"""
import json
import re
import subprocess
import tempfile
import sys
from pathlib import Path

from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build, chrome, export_html, ref_html, rel, report  # noqa: E402
REF_HTML = ref_html()
OURS = export_html("reference.export.html")
REF_JSON = build("reference.json")
SHOTS = build("pages")


PROBE = r"""
(async function () {
  const out = { pages: [] };
  const frame = document.createElement('iframe');
  frame.style.cssText = 'position:fixed;left:-9999px;width:1280px;height:720px;border:0';
  frame.src = TARGET;
  document.body.appendChild(frame);
  await new Promise((r) => { frame.onload = r; });
  await new Promise((r) => setTimeout(r, 500));
  const doc = frame.contentDocument;
  [...doc.querySelectorAll('.slide')].forEach((s) => {
    out.pages.push(s.textContent.replace(/\s+/g, ' ').trim());
  });
  const pre = document.createElement('pre');
  pre.id = 'probe-result';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
})();
"""


def probe_texts(html_path: Path) -> list[str]:
    harness = f"""<!doctype html><html><body style="margin:0">
<script>const TARGET = {json.dumps(html_path.as_uri())};</script><script>{PROBE}</script></body></html>"""
    with tempfile.NamedTemporaryFile("w", suffix=".html", delete=False, encoding="utf-8") as f:
        f.write(harness)
        hp = Path(f.name)
    try:
        dom = subprocess.run(
            [chrome(), "--headless=new", "--disable-gpu", "--allow-file-access-from-files",
             "--virtual-time-budget=15000", "--dump-dom", hp.as_uri()],
            capture_output=True, text=True, timeout=240).stdout
    finally:
        hp.unlink(missing_ok=True)
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针未产出结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))["pages"]


def screenshot(html: Path, n: int, out: Path):
    url = f"{html.as_uri()}#{n}"
    subprocess.run(
        [chrome(), "--headless=new", "--disable-gpu", "--hide-scrollbars",
         "--force-device-scale-factor=1", "--window-size=1280,720",
         "--virtual-time-budget=4000", f"--screenshot={out}", url],
        capture_output=True, timeout=120)
    return out


def diff_score(a: Path, b: Path):
    ia = Image.open(a).convert("L")
    ib = Image.open(b).convert("L")
    if ia.size != ib.size:
        ib = ib.resize(ia.size)
    d = ImageChops.difference(ia, ib)
    hist = d.histogram()
    total = ia.size[0] * ia.size[1]
    big = sum(hist[40:])          # 亮度差 ≥40 的像素
    mean = sum(i * c for i, c in enumerate(hist)) / total
    return big / total, mean


def side_by_side(ref: Path, ours: Path, out: Path):
    a = Image.open(ref).convert("RGB")
    b = Image.open(ours).convert("RGB")
    canvas = Image.new("RGB", (a.size[0], a.size[1] * 2 + 6), (24, 24, 28))
    canvas.paste(a, (0, 0))
    canvas.paste(b, (0, a.size[1] + 6))
    canvas.save(out)


def expected_chunks(page: dict) -> list[str]:
    """参考页里应该出现的文本块"""
    out = []
    for k in ("badge", "kicker", "heading", "lead", "section_num", "section_title", "thanks_sub", "note"):
        if page.get(k):
            out.append(page[k])
    out += page.get("tags", [])
    for it in page.get("items", []):
        if it["title"]:
            out.append(it["title"])
        if it["body"]:
            out.append(it["body"])
    for t in page.get("toc", []):
        # toc 文本形如 "01认识 Pi"（数字 + 名称）
        m = re.match(r"^(\d+)(.*)$", t["text"])
        if m:
            out.append(m.group(1))
            out.append(m.group(2).strip())
        else:
            out.append(t["text"])
    for row in page.get("table", []):
        out += row
    return [c.strip() for c in out if c and c.strip()]


def main() -> int:
    SHOTS.mkdir(exist_ok=True)
    ref_data = json.loads(REF_JSON.read_text(encoding="utf-8"))
    pages = ref_data["slides"]

    # 参考文件：关掉过渡与自动播放，保证截图是稳定的一页
    raw = REF_HTML.read_text(encoding="utf-8")
    raw = re.sub(r"window\.__AUTOPLAY__ = \{[^}]*\}", 'window.__AUTOPLAY__ = {"enabled": false}', raw)
    raw = raw.replace("</head>", "<style>*{transition:none!important;animation:none!important}</style></head>")
    ref_stable = build("reference.stable.html")
    ref_stable.write_text(raw, encoding="utf-8")

    raw_ours = OURS.read_text(encoding="utf-8").replace(
        "</head>", "<style>*{transition:none!important;animation:none!important}</style></head>")
    ours_stable = build("reference.ours.stable.html")
    ours_stable.write_text(raw_ours, encoding="utf-8")

    ours_texts = probe_texts(OURS)

    rows = []
    total_cov, total_big, total_mean = [], [], []
    for i, page in enumerate(pages):
        n = i + 1
        chunks = expected_chunks(page)
        mine = ours_texts[i] if i < len(ours_texts) else ""
        missing = [c for c in chunks if c.replace(" ", "") not in mine.replace(" ", "")]
        cov = 1 - len(missing) / max(1, len(chunks))

        ref_png = screenshot(ref_stable, n, SHOTS / f"p{i:02d}-ref.png")
        our_png = screenshot(ours_stable, n, SHOTS / f"p{i:02d}-ours.png")
        side_by_side(ref_png, our_png, SHOTS / f"p{i:02d}-side.png")
        big, mean = diff_score(ref_png, our_png)

        total_cov.append(cov)
        total_big.append(big)
        total_mean.append(mean)
        rows.append((i, page["type"], page["title"], cov, missing, big, mean))

    lines = [
        "# 逐页还原对比报告（参考样例 vs bench/build/reference.export.html）\n",
        f"- 参考：`{REF_HTML}`（25 页）",
        f"- 我们：`{rel(OURS)}`（由 `bench/build/reference.hppt.json` 导出）",
        f"- 平均文本覆盖：**{sum(total_cov)/len(total_cov)*100:.1f}%**",
        f"- 平均差异像素（亮度差≥40）：**{sum(total_big)/len(total_big)*100:.1f}%**",
        f"- 平均亮度差：**{sum(total_mean)/len(total_mean):.1f} / 255**\n",
        "| # | 类型 | 标题 | 文本覆盖 | 差异像素 | 平均亮度差 |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for i, typ, title, cov, missing, big, mean in rows:
        lines.append(f"| {i} | {typ} | {title} | {cov*100:.0f}% | {big*100:.1f}% | {mean:.1f} |")

    bad = [(i, m) for i, _, _, _, m, _, _ in rows if m]
    if bad:
        lines.append("\n## 缺失文本\n")
        for i, miss in bad:
            lines.append(f"- 第 {i} 页：{miss}")

    lines.append("\n## 并排对照图\n")
    lines.append("`bench/build/pages/pNN-side.png`（上：参考，下：我们）\n")
    (report("report-pages.md")).write_text("\n".join(lines) + "\n", encoding="utf-8")

    for i, typ, title, cov, missing, big, mean in rows:
        flag = "✅" if not missing else "⚠️"
        print(f"{flag} #{i:<2} {typ:<8} {title[:16]:<18} 文本 {cov*100:3.0f}%  差异 {big*100:5.1f}%  亮度差 {mean:5.1f}")
    print(f"\n平均文本覆盖 {sum(total_cov)/len(total_cov)*100:.1f}% · 平均差异 {sum(total_big)/len(total_big)*100:.1f}% → bench/reports/report-pages.md")
    return 0 if not bad else 1


if __name__ == "__main__":
    raise SystemExit(main())
