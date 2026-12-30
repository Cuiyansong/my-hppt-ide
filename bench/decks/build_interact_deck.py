#!/usr/bin/env python3
"""点击顺序 + hover 效果基准 deck（6 页）

  s1  reveal 点击顺序：4 个要点按 step 1→4 依次出现（stepEffect 交替）
  s2  focus 点击顺序：3 张卡片按 step 1→3 轮流高亮（spotlight 淡化其余）
  s3  hover 效果合集：4 种 hover（位移+描边 / 缩放 / 发光 / 变底色）+ transition + 文字 hover
  s6  hover 聚焦层级：hoverGroup 整卡联动 / pointer-events 穿透 / 不分组
  s4  点击联动 + hover：卡片 action=focus + focusGroup，点击切换高亮并带 hover 过渡
  s5  自动播放顺序覆盖：autoplay.slides.order=[3,1,2] + durations

用法：
  python3 bench/decks/build_interact_deck.py                # → bench/feature/interaction/interact.hppt.json
  cd src && cargo run --bin hppt-export -- ../bench/feature/interaction/interact.hppt.json ../bench/feature/interaction/interact.export.html
  python3 bench/checks/check_interact.py                    # → bench/reports/report-interact.md
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import feature  # noqa: E402

OUT = feature("interaction", "interact.hppt.json")

CARD_BG = "#16233c"


def text(el_id, x, y, w, h, body, size=26, weight=400, color="var(--fg)", **kw):
    d = {
        "id": el_id,
        "frame": {"x": x, "y": y, "w": w, "h": h, "rot": 0},
        "props": {"type": "text", "text": body, "size": size, "weight": weight,
                  "color": color, "align": "left"},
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


def slide(sid, name, elements, **kw):
    d = {"id": sid, "layout": "content", "type": "content", "name": name,
         "notes": "", "elements": elements}
    d.update(kw)
    return d


def main() -> int:
    deck = {
        "version": "0.1.0",
        "meta": {"title": "点击顺序与 hover 效果", "w": 1280, "h": 720},
        "theme": {
            "colors": {"bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd"},
            "fonts": {"heading": "system-ui, sans-serif", "body": "system-ui, sans-serif"},
            "light": {"bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078"},
        },
        "transition": {"type": "slide-y", "distance": 14, "duration": 340,
                       "easing": "ease", "directionAware": True},
        "chrome": {"progress": True, "dots": True, "counter": True, "nav": True,
                   "outline": True, "hint": True},
        "css": "",
        "js": "",
        "styles": {
            # 卡片底 / 卡片文字（多元素共享同一份命名样式）
            "card": {"background": CARD_BG, "border": "1px solid #1f2d47", "border-radius": "16px"},
            "chip": {"background": "#0e1a2f", "border": "1px solid #1f2d47", "border-radius": "999px"},
        },
        "autoplay": {"enabled": True, "autoStart": False, "autoStartDelay": 0.8,
                     "defaultDuration": 2.0, "slideDelay": 1.5, "slides": {}},
        "slides": [],
    }

    # ── s1：reveal 点击顺序（step 1→4 依次出现）────────────────────────────
    els = [text("s1-t0", 96, 64, 1000, 70, "① 点击顺序（reveal：逐个出现）", 40, 700)]
    items = [
        ("先出标题，再出要点", "stepEffect = fade-up（默认）", "fade-up"),
        ("第二组一起出现", "同 step 号的元素算一组", "fade"),
        ("第三组快速切入", "stepEffect = none（直接出现）", "none"),
        ("全部出完才翻页", "走完 4 步之后按 → 才离开本页", "fade-up"),
    ]
    for i, (head, sub, eff) in enumerate(items, start=1):
        y = 180 + (i - 1) * 120
        els.append(shape(f"s1-b{i}", 96, y, 1080, 96, CARD_BG, 14,
                         classes=["card"], step=i, stepEffect=eff))
        els.append(text(f"s1-h{i}", 128, y + 18, 700, 40, f"step {i} · {head}", 26, 700,
                        step=i, stepEffect=eff))
        els.append(text(f"s1-s{i}", 128, y + 56, 760, 30, sub, 16, 400, "var(--muted)",
                        step=i, stepEffect=eff))
    els.append(text("s1-foot", 96, 660, 1080, 30,
                    "每按一次 → / 空格 只走一步：1 → 2 → 3 → 4，然后才翻到下一页",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s1", "点击顺序 reveal", els, stepMode="reveal", spotlight=False))

    # ── s2：focus 点击顺序（全部在场，逐组高亮 + spotlight 淡化其余）────────
    els = [text("s2-t0", 96, 64, 1000, 70, "② 点击顺序（focus：逐组高亮）", 40, 700)]
    cards = ["指标 A", "指标 B", "指标 C"]
    for i, label in enumerate(cards, start=1):
        x = 96 + (i - 1) * 380
        kw = {"step": i, "focusable": True, "focusGroup": f"g{i}"}
        els.append(shape(f"s2-c{i}", x, 260, 340, 180, CARD_BG, 16, classes=["card"], **kw))
        els.append(text(f"s2-v{i}", x + 28, 292, 280, 60, f"{(i * 26)}%", 44, 700, **kw))
        els.append(text(f"s2-l{i}", x + 28, 360, 280, 40, label, 22, 400, "var(--muted)", **kw))
    els.append(text("s2-foot", 96, 620, 1080, 30,
                    "三张卡片一开始全在；每按一次 → 依次把 step 1 / 2 / 3 加 .active，其余淡化到 .34",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s2", "点击顺序 focus", els, stepMode="focus", spotlight=True))

    # ── s3：hover 效果合集（4 种 hover + transition）───────────────────────
    # 注意：扁平模型里 hover 只作用在“元素自己”身上 —— 文字压在卡片上会挡住形状的 hover，
    # 所以这里把文字放在卡片**下方**（不重叠），并在说明里写清楚。
    els = [text("s3-t0", 96, 64, 1000, 70, "③ hover 效果（states.hover + transition）", 40, 700)]
    hovers = [
        ("位移 + 描边", "translateY(-2px) + border-color",
         {"border-color": "#22d3ee", "transform": "translateY(-2px)"},
         {"color": "#22d3ee", "transform": "translateY(-2px)"},
         ["border-color", "transform", "color"]),
        ("放大", "scale(1.03) + 阴影",
         {"transform": "scale(1.03)", "box-shadow": "0 18px 40px -18px rgba(34,211,238,.55)"},
         {"color": "#22d3ee"},
         ["transform", "box-shadow", "color"]),
        ("发光", "box-shadow 外发光",
         {"box-shadow": "0 0 0 1px #22d3ee, 0 0 28px -6px #22d3ee"},
         {"color": "#22d3ee"},
         ["box-shadow", "color"]),
        ("换底色", "background-color 变化",
         {"background": "#1d3a5c", "border-color": "#22d3ee"},
         {"color": "#22d3ee"},
         ["background", "border-color", "color"]),
    ]
    for i, (title, desc, hover, cap_hover, props) in enumerate(hovers, start=1):
        x = 96 + (i - 1) * 285
        els.append(shape(f"s3-h{i}", x, 200, 250, 190, CARD_BG, 16, classes=["card"],
                         states={"hover": hover},
                         transition={"duration": 220, "easing": "ease", "properties": props}))
        # 文字在卡片下方：不与卡片重叠 → 鼠标落在卡片任意位置都能触发
        els.append(text(f"s3-ht{i}", x, 406, 250, 34, title, 24, 700,
                        states={"hover": cap_hover},
                        transition={"duration": 220, "easing": "ease"}))
        els.append(text(f"s3-hd{i}", x, 444, 250, 60, desc, 15, 400, "var(--muted)"))
    # 文字 hover：变色 + 下划线
    link = text("s3-link", 96, 540, 620, 46, "文字 hover：颜色变 --accent + 下划线", 24, 600)
    link["states"] = {"hover": {"color": "#22d3ee", "text-decoration": "underline"}}
    link["transition"] = {"duration": 180, "easing": "ease"}
    els.append(link)
    els.append(text("s3-foot", 96, 610, 1100, 30,
                    "hover 只作用在元素自己身上：文字压在卡片上会挡住卡片，所以文字放到卡片外；过渡 220ms，移开复原",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s3", "hover 效果", els))

    # ── s3b：hover 的「层级」由用户指定 ──────────────────────────────────
    #  A) 卡片底 + 文字写同一个 hoverGroup → 鼠标落在文字上，整张卡片也亮
    #  B) 卡片底带 hover，文字 style.pointer-events=none → 鼠标穿透文字，hover 落到卡片
    els = [text("s6-t0", 96, 64, 1100, 70, "④ hover 聚焦层级（hoverGroup / pointer-events）", 40, 700)]

    # A：hoverGroup 整卡联动（文字压在卡片上）
    els.append(shape("s6-a-bg", 96, 220, 420, 200, CARD_BG, 16, classes=["card"],
                     hoverGroup="hc-a",
                     states={"hover": {"border-color": "#22d3ee",
                                       "box-shadow": "0 0 0 1px #22d3ee"}},
                     transition={"duration": 220, "easing": "ease",
                                 "properties": ["border-color", "box-shadow"]}))
    els.append(text("s6-a-t1", 124, 256, 360, 44, "A：hoverGroup 整卡联动", 24, 700,
                    hoverGroup="hc-a",
                    states={"hover": {"color": "#22d3ee"}},
                    transition={"duration": 220, "easing": "ease"}))
    els.append(text("s6-a-t2", 124, 312, 360, 70, "鼠标落在文字上，卡片也一起描边发光", 16, 400,
                    "var(--muted)", hoverGroup="hc-a"))
    els.append(text("s6-a-cap", 96, 434, 420, 30, "hoverGroup: 底 + 文字同组", 15, 400, "var(--muted)"))

    # B：pointer-events 穿透（文字不吃鼠标，hover 落到卡片上）
    els.append(shape("s6-b-bg", 556, 220, 420, 200, CARD_BG, 16, classes=["card"],
                     states={"hover": {"border-color": "#22d3ee",
                                       "background": "#1d3a5c"}},
                     transition={"duration": 220, "easing": "ease",
                                 "properties": ["border-color", "background"]}))
    el = text("s6-b-t1", 584, 256, 360, 44, "B：pointer-events 穿透", 24, 700)
    el["style"] = {"pointer-events": "none"}
    els.append(el)
    el = text("s6-b-t2", 584, 312, 360, 70, "文字不吃鼠标，hover 穿透到卡片上", 16, 400, "var(--muted)")
    el["style"] = {"pointer-events": "none"}
    els.append(el)
    els.append(text("s6-b-cap", 556, 434, 420, 30,
                    "文字 style: pointer-events=none", 15, 400, "var(--muted)"))

    # C：什么都不写 → 只有鼠标下面那个元素自己变
    els.append(shape("s6-c-bg", 1016, 220, 168, 200, CARD_BG, 16, classes=["card"],
                     states={"hover": {"border-color": "#22d3ee"}},
                     transition={"duration": 220, "easing": "ease"}))
    els.append(text("s6-c-t1", 1036, 268, 150, 90, "C：默认\n只有自己被 hover", 18, 600))
    els.append(text("s6-c-cap", 1016, 434, 168, 30, "不分组", 15, 400, "var(--muted)"))

    els.append(text("s6-foot", 96, 520, 1100, 60,
                    "同一句 states.hover 可以写在任何 Element 上；要不要「整卡一起亮」由 hoverGroup 决定，"
                    "要不要「忽略文字」由 pointer-events 决定 —— 层级完全由用户指定",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s6", "hover 聚焦层级", els))

    # ── s4：点击联动 + hover（action=focus + focusGroup）──────────────────
    els = [text("s4-t0", 96, 64, 1000, 70, "④ 点击联动 + hover（focusGroup）", 40, 700)]
    for i, label in enumerate(["方案 A", "方案 B", "方案 C"], start=1):
        x = 96 + (i - 1) * 380
        kw = {
            "action": {"type": "focus"},
            "focusGroup": f"card{i}",
            "classes": ["card"],
            "states": {"hover": {"border-color": "#22d3ee", "transform": "translateY(-2px)"},
                       "active": {"border-color": "#22d3ee",
                                  "box-shadow": "0 0 0 1px #22d3ee, 0 0 26px -6px #22d3ee"}},
            "transition": {"duration": 220, "easing": "ease",
                           "properties": ["border-color", "transform", "box-shadow"]},
        }
        # 一张卡片 = 底 + 文字，两个元素共用同一个 focusGroup → 点任一成员一起高亮
        els.append(shape(f"s4-bg{i}", x, 260, 340, 170, CARD_BG, 16, **kw))
        els.append(text(f"s4-tx{i}", x + 28, 316, 280, 50, label, 26, 700, **kw))
    els.append(text("s4-foot", 96, 600, 1080, 30,
                    "点卡片：整张（底 + 文字，同 focusGroup）一起高亮、其余淡化；再点取消",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s4", "点击联动 + hover", els, spotlight=True))

    # ── s5：自动播放顺序覆盖（order 不是自然步号顺序）─────────────────────
    els = [text("s5-t0", 96, 64, 1100, 70, "⑤ 自动播放顺序可覆盖（order=[3,1,2]）", 40, 700)]
    for i, (label, dur) in enumerate([("第 1 步（最后播）", 2.0), ("第 2 步（第二个播）", 2.0),
                                      ("第 3 步（最先播）", 2.5)], start=1):
        y = 200 + (i - 1) * 130
        els.append(shape(f"s5-b{i}", 96, y, 1080, 100, CARD_BG, 14, classes=["card"], step=i))
        els.append(text(f"s5-t{i}", 132, y + 28, 900, 44, f"step {i} · {label}", 26, 700, step=i))
    els.append(text("s5-foot", 96, 620, 1100, 30,
                    "autoplay.slides.s5.order=[3,1,2] / durations=[2.5,2.0,2.0]：按 P 播放时先出 step 3",
                    16, 400, "var(--muted)"))
    deck["slides"].append(slide("s5", "自动播放顺序", els, stepMode="reveal"))
    deck["autoplay"]["slides"]["s5"] = {"order": [3, 1, 2], "durations": [2.5, 2.0, 2.0]}

    OUT.write_text(json.dumps(deck, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"生成 {len(deck['slides'])} 页 → {OUT.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
