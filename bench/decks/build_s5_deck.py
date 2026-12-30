#!/usr/bin/env python3
"""S5 基准 deck：3 页，覆盖 action(focus/goto)、foldable、states(hover/active)

  s1 点击聚焦：3 张卡片（底 + 文字，focusGroup 成组），slide.spotlight = true
  s2 跳页：一个文本带 action=goto s3
  s3 折叠 + 交互态：折叠开关带 foldable；一个元素带 states.hover/active + transition
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build  # noqa: E402

OUT = build("s5.hppt.json")


def text(el_id, x, y, w, h, body, size=26, weight=400, color="var(--fg)", **kw):
    d = {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {"type": "text", "text": body, "size": size, "weight": weight, "color": color, "align": "left"},
    }
    d.update(kw)
    return d


def shape(el_id, x, y, w, h, fill, radius=14, **kw):
    d = {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {"type": "shape", "fill": fill, "radius": radius},
    }
    d.update(kw)
    return d


def card(prefix, x, label, group):
    """一张卡片 = 底形状 + 文字，两个都挂 action=focus 与同一个 focusGroup"""
    kw = {"action": {"type": "focus"}, "focusGroup": group}
    return [
        shape(f"{prefix}-bg", x, 250, 340, 150, "#16233c", **kw),
        text(f"{prefix}-t", x + 22, 300, 300, 50, label, 24, 600, **kw),
    ]


def main() -> int:
    deck = {
        "version": "0.1.0",
        "meta": {"title": "S5 交互基准", "w": 1280, "h": 720},
        "theme": {
            "colors": {"bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd"},
            "fonts": {"heading": "system-ui, sans-serif", "body": "system-ui, sans-serif"},
            "light": {"bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078"},
        },
        "transition": {"type": "slide-y", "distance": 14, "duration": 340, "easing": "ease", "directionAware": True},
        "chrome": {"progress": True, "dots": True, "counter": True, "nav": True, "outline": True, "hint": False},
        "css": "",
        "js": "",
        "styles": {},
        "slides": [],
    }

    # s1 点击聚焦
    els = [text("s1-e0", 96, 64, 900, 70, "点击聚焦（focusGroup）", 40, 700)]
    els += card("s1-c1", 96, "A 卡片", "g1")
    els += card("s1-c2", 476, "B 卡片", "g2")
    els += card("s1-c3", 856, "C 卡片", "g3")
    deck["slides"].append(
        {"id": "s1", "layout": "content", "type": "content", "name": "点击聚焦", "spotlight": True,
         "notes": "", "elements": els}
    )

    # s2 goto
    el = text("s2-e1", 96, 300, 700, 70, "点我去第 3 页 →", 40, 700)
    el["action"] = {"type": "goto", "slide": "s3"}
    el["states"] = {"hover": {"color": "#22d3ee"}}
    el["transition"] = {"duration": 180, "easing": "ease"}
    deck["slides"].append(
        {"id": "s2", "layout": "content", "type": "content", "name": "跳页 goto",
         "notes": "", "elements": [text("s2-e0", 96, 64, 900, 70, "跳页（action=goto）", 40, 700), el]}
    )

    # s3 折叠 + 交互态
    els = [text("s3-e0", 96, 64, 900, 70, "折叠 + 交互态", 40, 700)]
    # 折叠开关：点它显示/隐藏 s3-x1 / s3-x2
    trig = text("s3-trig", 96, 200, 420, 56, "展开更多 ▼", 26, 600, "var(--accent)")
    trig["foldable"] = {"targets": ["s3-x1", "s3-x2"], "expanded": False, "more": "展开更多 ▼", "less": "收起 ▲"}
    els.append(trig)
    els.append(text("s3-x1", 96, 280, 900, 50, "被折叠的第一条（默认隐藏）", 24))
    els.append(text("s3-x2", 96, 340, 900, 50, "被折叠的第二条（默认隐藏）", 24))
    # 交互态元素
    hovercard = shape("s3-h1", 96, 440, 360, 120, "#16233c")
    hovercard["states"] = {
        "hover": {"border-color": "#22d3ee", "transform": "translateY(-2px)"},
        "active": {"box-shadow": "0 0 0 1px #22d3ee"},
    }
    hovercard["transition"] = {"duration": 220, "easing": "ease",
                               "properties": ["border-color", "transform", "box-shadow"]}
    els.append(hovercard)
    els.append(text("s3-h2", 120, 480, 300, 40, "hover / active 元素", 22, 600))
    deck["slides"].append(
        {"id": "s3", "layout": "content", "type": "content", "name": "折叠与交互态",
         "notes": "", "elements": els}
    )

    OUT.write_text(json.dumps(deck, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"生成 {len(deck['slides'])} 页 → s5.hppt.json")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
