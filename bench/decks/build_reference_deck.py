#!/usr/bin/env python3
"""bench/build/reference.json → bench/build/reference.hppt.json（25 页逐页还原，基于 schema）

设计：
  · 画布 1280×720（绝对坐标），按参考文件的 clamp() 令牌在 1280 宽下取定值
  · 组件外观走 deck.styles（命名样式类），颜色走 theme.colors（4 个） + theme.vars（其余变量）
  · 表格页用新加的 Props::Table；目录页用 action=goto；卡片用 focusGroup 可点击聚焦
"""
import json
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import build  # noqa: E402

REF = build("reference.json")
OUT = build("reference.hppt.json")

W, H = 1280, 720
X0 = 59              # 左右 padding（参考：clamp(18px,4.6vw,68px) → 58.88）
CW = 1162            # 内容宽度（max-width 1180 与 1162 取交集）
PAD_TOP = 32         # 上 padding（clamp(22px,4.4vh,54px) → 31.68）

# 参考文件的字号令牌在 1280 宽下的取值（clamp 后会变成定值）
FS = {
    "h1": 54, "h2": 33.28, "h3": 19, "lead": 16.64, "base": 13.44,
    "item": 16.64, "cap": 12.8, "sm": 12.8, "xs": 12, "toc": 15.36,
    "section": 115.2, "section_title": 40,
}


def units(s: str) -> float:
    """粗略的“字符宽度”（中文 1，英文/数字 0.55）"""
    return sum(1.0 if ord(c) > 127 else 0.55 for c in s)


def lines(text: str, width_px: float, font_px: float) -> int:
    if not text:
        return 0
    per_line = max(1.0, width_px / font_px)
    return max(1, math.ceil(units(text) / per_line))


def text_lines(text: str, width_px: float, font_px: float) -> list[str]:
    """按估算宽度硬折行（保留原文，供逐行放置）"""
    out, cur, acc = [], "", 0.0
    per_line = max(1.0, width_px / font_px)
    for ch in text:
        w = 1.0 if ord(ch) > 127 else 0.55
        if acc + w > per_line and cur:
            out.append(cur)
            cur, acc = "", 0.0
        cur += ch
        acc += w
    if cur:
        out.append(cur)
    return out or [""]


class Page:
    """一页的元素累加器"""

    def __init__(self, sid: str, ptype: str, name: str):
        self.sid = sid
        self.ptype = ptype
        self.name = name
        self.els: list[dict] = []
        self.n = 0

    def _id(self, tag: str) -> str:
        self.n += 1
        return f"{self.sid}-{tag}{self.n}"

    def text(self, x, y, w, h, body, size, weight=400, color="var(--fg)",
             align="left", classes=(), **kw):
        el = {
            "id": self._id("t"),
            "frame": {"x": round(x, 1), "y": round(y, 1), "w": round(w, 1), "h": round(h, 1), "rot": 0},
            "props": {"type": "text", "text": body, "size": size, "weight": weight,
                      "color": color, "align": align},
        }
        if classes:
            el["classes"] = list(classes)
        el.update(kw)
        self.els.append(el)
        return el

    def shape(self, x, y, w, h, fill, radius=0, classes=(), **kw):
        el = {
            "id": self._id("s"),
            "frame": {"x": round(x, 1), "y": round(y, 1), "w": round(w, 1), "h": round(h, 1), "rot": 0},
            "props": {"type": "shape", "fill": fill, "radius": radius},
        }
        if classes:
            el["classes"] = list(classes)
        el.update(kw)
        self.els.append(el)
        return el

    def table(self, x, y, w, h, header, rows, size=13.44, classes=("table",)):
        el = {
            "id": self._id("s"),
            "frame": {"x": round(x, 1), "y": round(y, 1), "w": round(w, 1), "h": round(h, 1), "rot": 0},
            "props": {"type": "table", "header": header, "rows": rows, "size": size, "stripe": False},
        }
        if classes:
            el["classes"] = list(classes)
        self.els.append(el)
        return el


def glow(p: Page):
    """参考文件里 .bg 的两层径向光晕（用两个全画布形状近似）"""
    p.shape(0, 0, W, H, "radial-gradient(780px 560px at 8% 0, var(--glow-1), transparent 62%)")
    p.shape(0, 0, W, H, "radial-gradient(780px 560px at 94% 96%, var(--glow-2), transparent 62%)")


def pills(p: Page, items, x, y, size=12.8):
    """tags：横向排列的胶囊（按字符宽度估算每个的宽度）"""
    gap = 8
    cx = x
    for t in items:
        w = max(48.0, units(t) * size + 30)
        p.text(cx, y, w, size * 2.2, t, size, 400, "var(--muted)", "center", ("tag",))
        cx += w + gap
    return y + size * 2.2


def card_height(w, body):
    """卡片按内容算出来的自然高度（标题 1 行 + 正文 n 行 + 上下内边距）"""
    pad_x, pad_y = 16, 15
    th = FS["item"] * 1.2
    bh = FS["base"] * 1.66
    n = lines(body, w - pad_x * 2, FS["base"])
    return pad_y * 2 + th + 6 + n * bh


def card(p: Page, x, y, w, title, body, group, h=None):
    """一张卡片 = 底形状 + 标题 + 正文（focusGroup 把它们绑成一组）

    `h` 给定就用它当卡片高度（同一行拉齐），缺省按内容算。
    """
    pad_x, pad_y = 16, 15
    inner_w = w - pad_x * 2
    th = FS["item"] * 1.2
    bh = FS["base"] * 1.66
    n = lines(body, inner_w, FS["base"])
    if h is None:
        h = card_height(w, body)
    kw = {"action": {"type": "focus"}, "focusGroup": group}
    p.shape(x, y, w, h, "var(--card)", 14, ("card",), **kw)
    p.text(x + pad_x, y + pad_y, inner_w, th, title, FS["item"], 700, "var(--fg)", "left", ("card-t",), **kw)
    p.text(x + pad_x, y + pad_y + th + 6, inner_w, n * bh, body, FS["base"], 400,
           "var(--muted)", "left", ("card-b",), **kw)
    return h


def build_content(p: Page, s: dict):
    """内容页：先按顶对齐排一遍估高度，再整体居中（参考文件的“安全垂直居中”）"""
    probe = Page(p.sid + "-measure", p.ptype, p.name)
    _content(probe, dict(s), PAD_TOP)
    lo = min(e["frame"]["y"] for e in probe.els if e["frame"]["y"] > 0.5) if probe.els else 0
    hi = max(e["frame"]["y"] + e["frame"]["h"] for e in probe.els
             if e["frame"]["w"] < W - 1 or e["frame"]["h"] < H - 1) if probe.els else 0
    used = hi - lo
    shift = max(0.0, (H - used) / 2 - lo) if used < H else 0.0
    _content(p, dict(s), PAD_TOP + shift)


def _content(p: Page, s: dict, y: float):
    if s["kicker"]:
        p.text(X0, y, CW, FS["xs"] * 1.4, s["kicker"], FS["xs"], 800, "var(--accent)", "left", ("kicker",))
        y += FS["xs"] * 1.4 + 12
    if s["heading"]:
        hh = FS["h2"] * 1.28
        p.text(X0, y, CW, hh, s["heading"], FS["h2"], 800, "var(--fg)", "left", ("h2",))
        y += hh + 14
    if s["lead"]:
        n = lines(s["lead"], CW, FS["lead"])
        lh = FS["lead"] * 1.72
        p.text(X0, y, CW, n * lh, s["lead"], FS["lead"], 400, "var(--fg)", "left", ("lead",))
        y += n * lh
    y += 14

    # 表格页
    if s["table"]:
        header, rows = s["table"][0], s["table"][1:]
        rh = 22 + FS["base"] * 1.4
        th = (1 if header else 0) * rh + len(rows) * rh
        p.table(X0, y, CW, th, header, rows)
        y += th + 14
        if s["note"]:
            nh = 16 * 2 + FS["lead"] * 1.7
            p.text(X0, y, CW, nh, s["note"], FS["lead"], 400, "var(--fg)", "left", ("note",),
                   style={"padding": "16px 18px"})
        return

    # 卡片网格
    items = s["items"]
    if not items:
        return
    cols = 2 if s["grid"] == "g2" else 3
    gap = 14
    cw = (CW - gap * (cols - 1)) / cols
    row_y = y
    for i in range(0, len(items), cols):
        row = items[i:i + cols]
        # 参考文件里卡片是 CSS grid（1fr + stretch）：**同一行等高**（行高 = 该行最高的卡片），
        # 不同行可以不同高。所以先量出这一行的最大高度，再让每张卡片都用它。
        hmax = max(card_height(cw, it["body"]) for it in row)
        for j, it in enumerate(row):
            card(p, X0 + j * (cw + gap), row_y, cw, it["title"], it["body"], f"g{p.n}-{i}-{j}",
                 h=hmax)
        row_y += hmax + gap


def build_cover(p: Page, s: dict):
    """封面：垂直居中（badge / h1 / lead / tags）"""
    parts = []
    if s["badge"]:
        parts.append(("badge", s["badge"], FS["xs"], 30))
    if s["heading"]:
        parts.append(("h1", s["heading"], FS["h1"], FS["h1"] * 1.16))
    if s["lead"]:
        n = lines(s["lead"], CW, FS["lead"])
        parts.append(("lead", s["lead"], FS["lead"], n * FS["lead"] * 1.72))
    total = sum(h for _, _, _, h in parts) + 14 * max(0, len(parts) - 1) + 40
    y = max(PAD_TOP, (H - total) / 2)
    for kind, body, size, h in parts:
        if kind == "badge":
            bw = max(80.0, units(body) * FS["xs"] + 34)
            p.text(X0, y, bw, 30, body, FS["xs"], 400, "var(--accent)", "center", ("badge",))
        elif kind == "h1":
            p.text(X0, y, CW, h, body, size, 800, "var(--fg)", "left", ("h1", "h1-grad"))
        else:
            p.text(X0, y, CW, h, body, size, 400, "var(--fg)", "left", ("lead",))
        y += h + 14
    if s["tags"]:
        pills(p, s["tags"], X0, y + 12)


def build_section(p: Page, s: dict):
    parts = 0.0
    if s["section_num"]:
        parts += FS["section"] * 1.0
    if s["section_title"]:
        parts += FS["section_title"] * 1.2 + 14
    y = max(PAD_TOP, (H - parts - 40) / 2)
    if s["section_num"]:
        p.text(X0, y, CW, FS["section"] * 1.0, s["section_num"], FS["section"], 800,
               "var(--accent)", "left", ("section-num",))
        y += FS["section"] * 1.0
    if s["section_title"]:
        p.text(X0, y, CW, FS["section_title"] * 1.2, s["section_title"], FS["section_title"],
               800, "var(--fg)", "left", ("section-title",))
        y += FS["section_title"] * 1.2 + 14
    if s["tags"]:
        pills(p, s["tags"], X0, y + 16)


def build_toc(p: Page, s: dict):
    """目录页：标题左对齐、列表宽 660 水平居中、整组垂直居中"""
    head_h = FS["h2"] * 1.28 + 14
    w = 660
    ih = 14 * 2 + FS["toc"] * 1.3
    n = len(s["toc"])
    list_h = n * ih + max(0, n - 1) * 10
    total = head_h + list_h
    top = max(PAD_TOP, (H - total) / 2)
    lx = X0 + (CW - w) / 2          # 列表水平居中（参考 .toc-list{max-width:660px} + margin auto）

    p.text(X0, top, CW, FS["h2"] * 1.28, s["heading"] or "目录", FS["h2"], 800,
           "var(--fg)", "left", ("h2",))
    y = top + head_h
    for i, t in enumerate(s["toc"]):
        body = t["text"]
        num, name = "", body
        for k in range(len(body)):
            if body[k].isdigit():
                num += body[k]
            else:
                name = body[k:]
                break
        ty = y + i * (ih + 10)
        # 参考 HTML 的 data-goto 是 **0 基页下标**（`show(parseInt(goto,10))`），
        # 我们的 slide id 是 `s{index+1}`（1 基），所以这里要 +1 —— 之前漏了，
        # 6 个目录条目全都偏了一页（点「02 核心机制」跳到第 6 页 差异化定位）。
        goto = f"s{int(t['goto']) + 1}"
        p.shape(lx, ty, w, ih, "var(--card)", 14, ("toc-item",), action={"type": "goto", "slide": goto})
        p.text(lx + 18, ty + 14, 40, FS["toc"] * 1.3, num, FS["toc"], 700, "var(--accent)", "left",
               ("toc-num",), action={"type": "goto", "slide": goto})
        p.text(lx + 62, ty + 14, w - 80, FS["toc"] * 1.3, name, FS["toc"], 400, "var(--fg)", "left",
               ("toc-label",), action={"type": "goto", "slide": goto})


def build_thanks(p: Page, s: dict):
    h1h = FS["h1"] * 1.16
    subh = FS["lead"] * 1.72
    total = h1h + 8 + subh
    y = (H - total) / 2
    p.text(X0, y, CW, h1h, s["heading"], FS["h1"], 800, "var(--fg)", "center", ("h1", "h1-grad"))
    y += h1h + 8
    if s["thanks_sub"] or s["lead"]:
        p.text(X0, y, CW, subh, s["thanks_sub"] or s["lead"], FS["lead"], 400,
               "var(--muted)", "center", ("thanks-sub",))


BUILDERS = {"cover": build_cover, "section": build_section, "toc": build_toc,
            "thanks": build_thanks, "content": build_content}


# ── 组件外观：命名样式类（与参考 CSS 对齐） ──
STYLES = {
    "kicker": {"letter-spacing": ".22em", "text-transform": "uppercase"},
    "h1": {"font-weight": "800", "line-height": "1.16"},
    "h1-grad": {"background": "linear-gradient(120deg, var(--fg), var(--accent) 45%, var(--violet))",
                "background-clip": "text", "color": "transparent"},
    "h2": {"font-weight": "800", "line-height": "1.28"},
    "lead": {"line-height": "1.72", "color": "var(--fg)", "opacity": ".92"},
    "card": {"background": "var(--card)", "border": "1px solid var(--line)", "border-radius": "14px",
             "box-shadow": "var(--shadow)", "backdrop-filter": "blur(10px)"},
    "card-t": {"font-weight": "700", "line-height": "1.2"},
    "card-b": {"line-height": "1.66", "color": "var(--muted)"},
    "note": {"background": "var(--hl-bg)", "border": "1px solid var(--hl-line)", "border-radius": "14px"},
    "badge": {"border": "1px solid var(--hl-line)", "background": "var(--hl-bg)",
              "border-radius": "999px", "color": "var(--accent)"},
    "tag": {"border": "1px solid var(--line)", "border-radius": "999px", "color": "var(--muted)"},
    "section-num": {"font-weight": "800", "line-height": "1", "color": "var(--accent)", "opacity": ".85"},
    "section-title": {"font-weight": "800", "line-height": "1.2"},
    "toc-item": {"background": "var(--card)", "border": "1px solid var(--line)", "border-radius": "14px"},
    "toc-num": {"font-weight": "700"},
    "toc-label": {"line-height": "1.3"},
    "thanks-sub": {"color": "var(--muted)"},
    "table": {"background": "var(--card)", "border": "1px solid var(--line)", "border-radius": "14px"},
}

# 交互态（对应参考的 hover / active 反馈）
STATES = {
    "toc-item": {"hover": {"border-color": "var(--accent)"}, "active": {}},
    "card": {"hover": {"border-color": "var(--hl-line)"}, "active": {}},
}


def main() -> int:
    ref = json.loads(REF.read_text(encoding="utf-8"))
    vd, vl = ref["vars_dark"], ref["vars_light"]

    tok = {"bg": vd.get("bg"), "fg": vd.get("ink"), "accent": vd.get("cyan"), "muted": vd.get("muted")}
    extra_dark = {k: v for k, v in vd.items() if k not in ("bg", "ink", "cyan", "muted")}
    extra_light = {k: v for k, v in vl.items() if k not in ("bg", "ink", "cyan", "muted")}

    styles = {}
    for name, decls in STYLES.items():
        styles[name] = decls

    deck = {
        "version": "0.1.0",
        "meta": {"title": ref["title"], "w": W, "h": H},
        "theme": {
            "colors": {k: v for k, v in tok.items() if v},
            "fonts": {"heading": "system-ui, -apple-system, \"PingFang SC\", sans-serif",
                      "body": "system-ui, -apple-system, \"PingFang SC\", sans-serif"},
            "vars": extra_dark,
            "light": {
                "bg": vl.get("bg"), "fg": vl.get("ink"), "accent": vl.get("cyan"), "muted": vl.get("muted"),
                "vars": extra_light,
            },
            "mode": "dark",
            "remember": True,
        },
        "transition": {"type": "slide-y", "distance": 14, "duration": 340, "easing": "ease",
                       "directionAware": True},
        "autoplay": {"enabled": True, "autoStart": False, "autoStartDelay": 0.8,
                     "defaultDuration": 2.0, "slideDelay": 1.5, "slides": {}},
        "chrome": {"progress": True, "dots": True, "counter": True, "nav": True, "outline": True, "hint": True},
        "css": "",
        "js": "",
        "styles": styles,
        "slides": [],
    }

    for s in ref["slides"]:
        sid = f"s{s['index'] + 1}"
        p = Page(sid, s["type"], s["title"])
        glow(p)
        BUILDERS[s["type"]](p, s)
        slide = {
            "id": sid,
            "layout": {"cover": "title", "thanks": "closing"}.get(s["type"], "content"),
            "type": s["type"],
            "name": s["title"],
            "notes": "",
            "elements": p.els,
        }
        deck["slides"].append(slide)

    OUT.write_text(json.dumps(deck, ensure_ascii=False, indent=2), encoding="utf-8")

    els = sum(len(s["elements"]) for s in deck["slides"])
    print(f"生成 {len(deck['slides'])} 页 / {els} 个元素 → reference.hppt.json")
    by_type = {}
    for s in deck["slides"]:
        by_type[s["type"]] = by_type.get(s["type"], 0) + 1
    print("  type:", by_type, "| styles:", len(styles), "| vars:", len(extra_dark))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
