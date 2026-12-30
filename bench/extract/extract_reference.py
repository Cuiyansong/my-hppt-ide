#!/usr/bin/env python3
"""从参考样例 HTML 抽出「逐页结构 + 文本」→ bench/build/reference.json

输出每页的：页型 / 标题 / kicker / lead / 章节号 / tags / 卡片(items) / 表格 / 目录条 /
折叠标记 / note 文案 / 主题变量（dark + light）。

用法: python3 bench/extract/extract_reference.py [/tmp/ref-slide.html]
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import lxml.html  # noqa: E402

from common import build, ref_html, rel  # noqa: E402

SRC = Path(sys.argv[1]) if len(sys.argv) > 1 else ref_html()
OUT = build("reference.json")


def text(node) -> str:
    if node is None:
        return ""
    return re.sub(r"\s+", " ", node.text_content()).strip()


def first(root, xpath):
    r = root.xpath(xpath)
    return r[0] if r else None


def main() -> int:
    doc = lxml.html.parse(str(SRC)).getroot()

    # 主题变量
    style = "\n".join(s.text or "" for s in doc.xpath("//style"))
    root_vars = dict(re.findall(r"--([a-z0-9-]+):\s*([^;]+);", re.search(r":root\s*\{(.*?)\}", style, re.S).group(1)))
    light_block = re.search(r'html\[data-theme="light"\]\s*\{(.*?)\}', style, re.S)
    light_vars = dict(re.findall(r"--([a-z0-9-]+):\s*([^;]+);", light_block.group(1))) if light_block else {}

    slide_nodes = doc.xpath('//section[contains(concat(" ",normalize-space(@class)," ")," slide ")]')
    slides = []

    for node in slide_nodes:
        idx = int(node.get("data-index") or len(slides))
        typ = node.get("data-type") or "content"
        page = {
            "index": idx,
            "type": typ,
            "title": node.get("data-title") or "",
        }

        page["badge"] = text(first(node, ".//span[contains(@class,'badge')]"))
        page["kicker"] = text(first(node, ".//div[contains(@class,'kicker')]"))
        page["heading"] = text(first(node, ".//h1")) or text(first(node, ".//h2"))
        page["lead"] = text(first(node, ".//p[contains(@class,'lead')]"))
        page["section_num"] = text(first(node, ".//div[contains(@class,'section-num')]"))
        page["section_title"] = text(first(node, ".//div[contains(@class,'section-title')]"))
        page["thanks_sub"] = text(first(node, ".//p[contains(@class,'thanks-sub')]"))
        page["center"] = first(node, ".//div[contains(@class,'center')]") is not None
        page["tags"] = [text(s) for s in node.xpath(".//div[contains(@class,'tags')]//span")]

        # 卡片（item）：标题 b + 正文 p；foldable 里带 extra 的算“折叠项”
        items = []
        for it in node.xpath(".//div[contains(concat(' ',normalize-space(@class),' '),' item ')]"):
            cls = it.get("class") or ""
            items.append({
                "title": text(first(it, "./b")),
                "body": text(first(it, "./p")),
                "extra": " extra " in f" {cls} ",
            })
        page["items"] = items

        grid = first(node, ".//div[contains(@class,'grid')]")
        if grid is not None:
            cls = grid.get("class") or ""
            page["grid"] = "g3" if " g3 " in f" {cls} " else ("g2" if " g2 " in f" {cls} " else "")
            page["foldable"] = "foldable" in cls
            page["fold_more"] = text(first(grid, ".//button[contains(@class,'fold-more')]"))
        else:
            page["grid"] = ""
            page["foldable"] = False

        # 表格
        tbl = first(node, ".//table")
        if tbl is not None:
            rows = []
            for tr in tbl.xpath(".//tr"):
                rows.append([text(c) for c in tr.xpath("./th | ./td")])
            page["table"] = rows
        else:
            page["table"] = []

        # 目录条
        page["toc"] = [
            {"goto": b.get("data-goto"), "text": text(b)}
            for b in node.xpath(".//button[contains(@class,'toc-entry')]")
        ]

        # 提示条
        page["note"] = text(first(node, ".//section[contains(@class,'note')]//p"))

        slides.append(page)

    data = {
        "source": SRC.name,
        "title": text(first(doc, ".//title")),
        "vars_dark": root_vars,
        "vars_light": light_vars,
        "slides": slides,
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")

    kinds = {}
    for s in slides:
        kinds[s["type"]] = kinds.get(s["type"], 0) + 1
    print(f"抽出 {len(slides)} 页 → {rel(OUT)}")
    print("  type:", kinds)
    print("  卡片总数:", sum(len(s["items"]) for s in slides),
          "| 表格页:", sum(1 for s in slides if s["table"]),
          "| 折叠页:", sum(1 for s in slides if s["foldable"]),
          "| 目录条:", sum(len(s["toc"]) for s in slides))
    print("  第 8 页样例:", {k: slides[7][k] for k in ("type", "heading", "kicker", "grid", "foldable")})
    print("  items[0..2]:", slides[7]["items"][:3])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
