#!/usr/bin/env python3
"""把 bench/build/reference.json → 我们的 deck（bench/build/bench.hppt.json）

只做「结构保真」：页数、页型、标题、大纲名、正文文本、双主题色、chrome 开关。
不做「视觉保真」：参考文件是流式排版 + clamp() 字号，我们是 1280×720 绝对画布。
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build, rel  # noqa: E402

REF = build("reference.json")
OUT = build("bench.hppt.json")

W, H = 1280, 720


def text(el_id, x, y, w, h, body, size, weight=400, color="var(--fg)", align="left"):
    return {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {
            "type": "text",
            "text": body,
            "size": size,
            "weight": weight,
            "color": color,
            "align": align,
        },
    }


def shape(el_id, x, y, w, h, fill="var(--accent)", radius=4):
    return {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {"type": "shape", "fill": fill, "radius": radius},
    }


def main() -> int:
    ref = json.loads(REF.read_text(encoding="utf-8"))
    vd, vl = ref["vars_dark"], ref["vars_light"]

    deck = {
        "version": "0.1.0",
        "meta": {"title": ref["title"], "w": W, "h": H},
        "theme": {
            "colors": {
                "bg": vd.get("bg", "#05080f"),
                "fg": vd.get("ink", "#e6edf7"),
                "accent": vd.get("cyan", "#22d3ee"),
                "muted": vd.get("muted", "#9aa8bd"),
            },
            "fonts": {
                "heading": 'system-ui, -apple-system, "PingFang SC", sans-serif',
                "body": 'system-ui, -apple-system, "PingFang SC", sans-serif',
            },
            "light": {
                "bg": vl.get("bg", "#f5f8fd"),
                "fg": vl.get("ink", "#0f172a"),
                "accent": vl.get("cyan", "#0e7490"),
                "muted": vl.get("muted", "#526078"),
            },
        },
        # 自动播放：与参考文件 __AUTOPLAY__ 对齐（enabled/autoStart/2.0/1.5，第 4 页 focus）
        "autoplay": {
            "enabled": True,
            "autoStart": True,
            "defaultDuration": 2.0,
            "slideDelay": 1.5,
            "slides": {"s4": {"focus": True}},
        },
        "css": "",
        "js": "",
        "chrome": {
            "progress": True,
            "dots": True,
            "counter": True,
            "nav": True,
            "outline": True,
            "hint": True,
        },
        "slides": [],
    }

    section_no = 0
    for s in ref["slides"]:
        sid = f"s{s['index'] + 1}"
        t = s["type"]
        layout = {"cover": "title", "thanks": "closing"}.get(t, "content")

        # reference.json v2：items 是 {title, body, extra} 字典，toc 是 {goto, text}
        body_parts = [s["lead"]] if s["lead"] else []
        body_parts += [
            (f"{it['title']} — {it['body']}" if it.get("body") else it.get("title", ""))
            for it in s["items"]
        ]
        if s["toc"]:
            body_parts = ["\n".join(f"· {t['text']}" for t in s["toc"])]
        body = "\n\n".join([p for p in body_parts if p])

        elements = []
        if t in ("cover", "thanks"):
            elements.append(shape(f"{sid}-e0", 96, 180, 120, 8))
            elements.append(text(f"{sid}-e1", 96, 220, 1000, 140, s["heading"], 68, 700))
            if body:
                elements.append(text(f"{sid}-e2", 96, 380, 1000, 200, body, 26, 400, "var(--muted)"))
        elif t == "section":
            section_no += 1
            elements.append(text(f"{sid}-e0", 96, 200, 400, 160, f"{section_no:02d}", 120, 800, "var(--accent)"))
            elements.append(text(f"{sid}-e1", 96, 380, 1000, 100, s["heading"], 56, 700))
            if body:
                elements.append(text(f"{sid}-e2", 96, 500, 1000, 120, body, 22, 400, "var(--muted)"))
        else:  # content / toc
            elements.append(text(f"{sid}-e1", 96, 72, 1088, 90, s["heading"], 42, 700))
            if body:
                size = 20 if len(body) > 400 else 24
                elements.append(text(f"{sid}-e2", 96, 190, 1088, 460, body, size, 400))

        deck["slides"].append(
            {
                "id": sid,
                "layout": layout,
                "type": t,
                "name": s["title"],
                "notes": "",
                "elements": elements,
            }
        )

    OUT.write_text(json.dumps(deck, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"生成 {len(deck['slides'])} 页 → {rel(OUT)}")
    types = {}
    for sl in deck["slides"]:
        types[sl["type"]] = types.get(sl["type"], 0) + 1
    print("  type:", types, "| chrome:", deck["chrome"])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
