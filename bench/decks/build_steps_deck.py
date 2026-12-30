#!/usr/bin/env python3
"""S2 基准 deck：3 页，覆盖 transition + stepMode=reveal + stepMode=focus + spotlight

S2 的对比项不是「和参考文件比」——参考文件的步骤动画只由自动播放（P）驱动，
要等 S3 才能两边对照；这里先验证我们自己导出的行为是否与设计一致。
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build  # noqa: E402

OUT = build("steps.hppt.json")


def text(el_id, x, y, w, h, body, size=26, weight=400, color="var(--fg)", **kw):
    d = {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {"type": "text", "text": body, "size": size, "weight": weight, "color": color, "align": "left"},
    }
    d.update(kw)
    return d


def card(el_id, x, y, w, h, label, **kw):
    """一个矩形 + 上面一行字（同一 step，会一起出现/高亮）"""
    return [
        {"id": f"{el_id}-bg", "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
         "props": {"type": "shape", "fill": "#1e293b", "radius": 12},
         "classes": ["card"], **kw},
        text(f"{el_id}-t", x + 20, y + 18, w - 40, 40, label, 22, 600, **kw),
    ]


def main() -> int:
    deck = {
        "version": "0.1.0",
        "meta": {"title": "S2 步骤基准", "w": 1280, "h": 720},
        "theme": {
            "colors": {"bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd"},
            "fonts": {"heading": "system-ui, sans-serif", "body": "system-ui, sans-serif"},
            "light": {"bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078"},
        },
        "transition": {"type": "slide-y", "distance": 14, "duration": 340, "easing": "ease", "directionAware": True},
        # 自动播放：check_autoplay.py 依赖这三个数值（0.6s 一步 / 0.3s 页间停顿 / s2 走 focus）
        "autoplay": {"enabled": True, "autoStart": False, "autoStartDelay": 0.8,
                     "defaultDuration": 0.6, "slideDelay": 0.3, "slides": {"s2": {"focus": True}}},
        "chrome": {"progress": True, "dots": True, "counter": True, "nav": True, "outline": True, "hint": True},
        "css": ".card{border:1px solid #1e293b}",
        "js": "",
        "styles": {"card": {"border": "1px solid #334155", "background": "linear-gradient(135deg,#0f172a,#111c33)"}},
        "slides": [],
    }

    # 1) reveal：三张卡片逐条出现
    els = [text("s1-e0", 96, 64, 900, 70, "reveal：逐条出现", 40, 700)]
    for n, label in enumerate(["第一张卡片 · step 1", "第二张卡片 · step 2", "第三张卡片 · step 3"], start=1):
        els += card(f"s1-c{n}", 96 + (n - 1) * 360, 260, 320, 140, label, step=n)
    deck["slides"].append(
        {"id": "s1", "layout": "content", "type": "content", "name": "reveal 步骤",
         "stepMode": "reveal", "spotlight": False, "notes": "", "elements": els}
    )

    # 2) focus：三张卡片一开始都在场，再轮流高亮
    els = [text("s2-e0", 96, 64, 900, 70, "focus：全部在场，轮流高亮", 40, 700)]
    for n, label in enumerate(["A 卡片 · step 1", "B 卡片 · step 2", "C 卡片 · step 3"], start=1):
        els += card(f"s2-c{n}", 96 + (n - 1) * 360, 260, 320, 140, label, step=n, focusable=True)
    deck["slides"].append(
        {"id": "s2", "layout": "content", "type": "content", "name": "focus 步骤",
         "stepMode": "focus", "spotlight": True, "notes": "", "elements": els}
    )

    # 3) 普通页（无步骤）——用于验证 stepBack 之后正常翻页
    deck["slides"].append(
        {"id": "s3", "layout": "content", "type": "content", "name": "普通页", "notes": "",
         "elements": [text("s3-e0", 96, 64, 900, 70, "普通页（无步骤）", 40, 700)]}
    )

    OUT.write_text(json.dumps(deck, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"生成 {len(deck['slides'])} 页 → steps.hppt.json（transition=slide-y/14px/340ms）")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
