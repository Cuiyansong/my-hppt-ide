#!/usr/bin/env python3
"""动效检查（文字光影 + m-* 内置类 + 四条闸门 + 背景不动）

校验每一条：
  · 光影只给**首页（cover）与尾页（thanks）的标题**，且 `alternate` 往返（左→右→右→左循环）：`html[data-theme="dark"] .slide.active[data-type="cover"]
    .c-h1-grad > .tx > span{…}`（渐变标题动自己的渐变）/ `… .c-h1:not(.c-h1-grad)`（纯色标题用光带）/
    `html[data-theme="jbf-blue"] … .c-h1`（纯色主题一律光带）；**不是**整页文字，也**没有** `.slide::before` 背景光斑层
  · 背景确实不动：`.slide` 的 `background-image: none`、`::before` 的 `content: none`
  · 冻结到 4% 与 96% 两帧：亮带中心 x = (1-size)·P + size/2 **变大**（左→右；P 本身是递减的）
  · 时长 = 封面标题框宽 / 主题的 `glow.speed`（clamp 5–40s）：标题框宽砍到 1/3，时长也变 1/3（速度自适应）
  · 封面标题之外**没有任何文字**挂光带（封面的副标/标签、其它页的标题 `animationName: none`）
  · 渐变标题（`h1-grad`）保留自己的渐变（`linear-gradient(120deg…)`），只是让它流动
  · 关得掉：`html.no-anim` / `--force-prefers-reduced-motion` → 两帧位移相同
  · 切方案（data-theme=light）→ 光带参数跟着主题（18s / #0e7490）
  · `deck.theme.motion=false` → 导出件里一条动效 CSS 都没有

用法: python3 bench/checks/check_motion.py
"""
import json
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import EXPORT_BIN, build, chrome, report  # noqa: E402

DECK = build("bench.hppt.json")            # 没有渐变文字：grep 文字光带
REF = build("reference.hppt.json")         # 有 h1-grad：验封面标题光带
THEMES = Path(__file__).resolve().parents[2] / "src" / "assets" / "themes.all.json"

# 动画冻结到确定帧（bench 不能"等一会儿再截图"——虚拟时间不可靠，要 pause+seek）
SEEK = r"""
<script>
(function () {
  setTimeout(run, 500);          // 等导出壳 show() 把当前页标上 .active
  function run() {
    var out = {};
    // 当前激活页如果是首页/尾页就用它（否则用首页）—— 尾页激活时也能测
    var act = document.querySelector('.slide.active');
    var actType = act ? (act.getAttribute('data-type') || '') : '';
    var cover = (act && (actType === 'cover' || actType === 'thanks'))
      ? act
      : (document.querySelector('.slide[data-type="cover"]') || document.querySelectorAll('.slide')[0]);
    out.measuredType = cover.getAttribute('data-type');
    var other = document.querySelector('.slide:not([data-type="cover"])') || cover;
    var titleSpan = cover.querySelector('.c-h1 > .tx > span') || cover.querySelector('.el-text > .tx > span');
    var sideSpan = cover.querySelectorAll('.el-text:not(.c-h1) > .tx > span')[0];
    var otherSpan = other.querySelector('.c-h2 > .tx > span') || other.querySelector('.el-text > .tx > span');

    out.playStates = {
      cur: titleSpan ? getComputedStyle(titleSpan).animationPlayState : null,
      sideName: sideSpan ? getComputedStyle(sideSpan).animationName : null,
      otherName: otherSpan ? getComputedStyle(otherSpan).animationName : null
    };
    out.titleClass = titleSpan ? titleSpan.parentElement.parentElement.className : null;
    out.dir = titleSpan ? getComputedStyle(titleSpan).animationDirection : null;
    // 往返：one-way 时长 = d；第一趟 k∈(0,1) 应 P 递减（左→右），第二趟 k∈(1,2) 应 P 递增（右→左）
    (function () {
      if (!titleSpan) return;
      var d = null;
      document.getAnimations().forEach(function (a) {
        if ((a.animationName || '') === 'mTextSweep') d = (a.effect && a.effect.getComputedTiming().duration) || null;
      });
      if (!d) return;
      out.pingpong = [0.3, 0.7, 1.3, 1.7].map(function (k) {
        document.getAnimations().forEach(function (a) { a.pause(); a.currentTime = d * k; });
        return getComputedStyle(titleSpan).backgroundPosition;
      });
    })();
    out.frames = [0.04, 0.96].map(function (f) {
      document.getAnimations().forEach(function (a) {
        a.pause();
        var d = (a.effect && a.effect.getComputedTiming().duration) || 1000;
        a.currentTime = d * f;
      });
      var cs = titleSpan ? getComputedStyle(titleSpan) : null;
      var slideCss = getComputedStyle(cover);
      var before = getComputedStyle(cover, '::before');
      return {
        f: f,
        pos: cs ? cs.backgroundPosition : null,
        clip: cs ? (cs.webkitBackgroundClip || cs.backgroundClip) : null,
        name: cs ? cs.animationName : null,
        dur: cs ? cs.animationDuration : null,
        bg: cs ? (cs.backgroundImage || '').slice(0, 44) : null,
        slideBgImage: slideCss.backgroundImage,
        slideBgColor: slideCss.backgroundColor,
        beforeContent: before.content
      };
    });
    if (MUTATE) {
      document.documentElement.classList.add('no-anim');
      out.noanim = [0.04, 0.96].map(function (f) {
        document.getAnimations().forEach(function (a) {
          a.pause();
          var d = (a.effect && a.effect.getComputedTiming().duration) || 1000;
          a.currentTime = d * f;
        });
        return titleSpan ? getComputedStyle(titleSpan).backgroundPosition : null;
      });
    }
    if (THEME) {
      document.documentElement.dataset.theme = THEME;
      var ds = getComputedStyle(document.documentElement);
      out.byTheme = {
        dur: ds.getPropertyValue('--m-glow-dur').trim(),
        color: ds.getPropertyValue('--m-glow-c1').trim()
      };
    }
    var pre = document.createElement('pre');
    pre.id = 'probe-result';
    pre.textContent = JSON.stringify(out);
    document.body.appendChild(pre);
  }
})();
</script>
"""


def export(deck: Path, out: Path) -> str:
    r = subprocess.run([str(EXPORT_BIN), str(deck), str(out)], capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(r.stderr.strip())
    return out.read_text(encoding="utf-8")


def probe(html: Path, *, mutate=False, theme="", extra_args=(), last_slide=None) -> dict:
    src = html.read_text(encoding="utf-8")
    js = SEEK.replace("MUTATE", "true" if mutate else "false").replace("THEME", json.dumps(theme))
    tmp = html.with_name(html.stem + ".probe.html")
    tmp.write_text(src.replace("</body>", js + "</body>"), encoding="utf-8")
    args = [chrome(), "--headless=new", "--disable-gpu", "--window-size=1280,720",
            "--virtual-time-budget=4000", *extra_args, "--dump-dom",
            tmp.as_uri() + "#" + str(last_slide or 1)]
    dom = subprocess.run(args, capture_output=True, text=True, timeout=180).stdout
    m = re.search(r'<pre id="probe-result">(.*?)</pre>', dom, re.S)
    if not m:
        raise RuntimeError("探针无结果")
    import html as H
    return json.loads(H.unescape(m.group(1)))


def pct(pos: str):
    m = re.search(r'(-?[\d.]+)%', pos or "")
    return float(m.group(1)) if m else None


def band_x(pos: str, size_pct=300.0):
    """亮带中心在文字框里的相对位置（0 = 左边缘，1 = 右边缘）。

    `background-position` 的百分比 P 表示「图的 P% 点对齐容器的 P% 点」→
    偏移 = (1 - size) * P，而亮带在图的 50% 处 → x = (1 - size) * P + size / 2。
    （所以 P 越大图越靠左；左→右必须是 P 递减。）
    """
    p = pct(pos)
    if p is None:
        return None
    size = size_pct / 100.0
    return (1.0 - size) * (p / 100.0) + size / 2.0


def cover_dur(deck: Path, themes: Path, w_override=None) -> str:
    """按 `dur = 封面标题框宽 / glow.speed`（clamp 5–40s）算期望时长（秒，1 位小数内比对）。"""
    d = json.loads(deck.read_text(encoding="utf-8"))
    t = json.loads(themes.read_text(encoding="utf-8"))
    mode = (d.get("theme") or {}).get("mode") or "dark"
    sch = t["base"][mode] if mode in ("dark", "light") else t["schemes"][mode]
    speed = sch["design"]["spec"]["motion"]["glow"]["speed"]
    cover = next(s for s in d["slides"] if s.get("layout") == "title" or s.get("type") == "cover")
    title = next(e for e in cover["elements"] if e.get("classes") and any(c in ("h1", "h1-grad") for c in e["classes"]))
    w = w_override if w_override is not None else title["frame"]["w"]
    return f"{max(5.0, min(40.0, w / speed)):.2f}"


def check(name: str, got, want) -> bool:
    ok = got == want
    print(f"  {'✅' if ok else '❌'} {name:46s} 期望={want!s:28s} 实际={got}")
    return ok


def main() -> int:
    rows = []
    html = build("motion.export.html")
    css = export(DECK, html)
    style = re.search(r'<style id="theme-css">(.*?)</style>', css, re.S)
    style = style.group(1) if style else ""

    print("\n① 导出件里的动效 CSS（dark 主题，光影只作用于首页标题）")
    rows.append(("文字光带关键帧", check("有 @keyframes mTextSweep", "@keyframes mTextSweep{" in style, True)))
    rows.append(("渐变主题：封面渐变标题动自己的渐变",
                 check('html[data-theme="dark"] … .c-h1-grad > .tx > span',
                       'html[data-theme="dark"] .slide.active[data-type="cover"] .c-h1-grad > .tx > span{' in style, True)))
    rows.append(("渐变主题：纯色封面标题用光带",
                 check('html[data-theme="dark"] … .c-h1:not(.c-h1-grad)',
                       'html[data-theme="dark"] .slide.active[data-type="cover"] .c-h1:not(.c-h1-grad) > .tx > span{' in style, True)))
    rows.append(("纯色主题（jbf-blue）：封面标题一律光带",
                 check('html[data-theme="jbf-blue"] … .c-h1 > .tx > span',
                       'html[data-theme="jbf-blue"] .slide.active[data-type="cover"] .c-h1 > .tx > span{' in style, True)))
    rows.append(("尾页（thanks）也有光带",
                 check('html[data-theme="dark"] … [data-type="thanks"] .c-h1-grad',
                       'html[data-theme="dark"] .slide.active[data-type="thanks"] .c-h1-grad > .tx > span{' in style, True)))
    rows.append(("纯色主题的尾页也有光带",
                 check('html[data-theme="jbf-blue"] … [data-type="thanks"] .c-h1',
                       'html[data-theme="jbf-blue"] .slide.active[data-type="thanks"] .c-h1 > .tx > span{' in style, True)))
    rows.append(("往返：animation 带 alternate",
                 check("infinite alternate", "animation:mTextSweep var(--m-glow-dur,16s) linear infinite alternate;" in style, True)))
    rows.append(("不是整页文字（没有 .el-text 全局光带）",
                 check("无 .slide.active .el-text", ".slide.active .el-text" in style, False)))
    rows.append(("底色用 currentColor（不改文字本色）",
                 check("linear-gradient(…currentColor…)",
                       "linear-gradient(90deg,currentColor 0%,currentColor 36%," in style, True)))
    rows.append(("没有背景光斑层", check("无 .slide::before 光斑 / 无 mGlowDiag",
                                        (".slide::before{" in style) or ("mGlowDiag" in style), False)))
    rows.append(("主题时长", check("--m-glow-dur:16s", "--m-glow-dur:16s;" in style, True)))
    rows.append(("光带颜色走主题变量", check("--m-glow-c1:var(--accent)", "--m-glow-c1:var(--accent);" in style, True)))
    rows.append(("m- 内置类齐", check("m-shimmer / m-breathe 都在",
                                      ".c-m-shimmer{" in style and ".c-m-breathe{" in style, True)))
    rows.append(("四条闸门齐", check("reduce / print / offSlide / editing / no-anim",
                                      all(k in style for k in ["prefers-reduced-motion", "@media print{",
                                                             ".slide:not(.active)::before", "html.editing ", "html.no-anim "]), True)))
    rows.append(("闸门每条选择器都带前缀（html.no-anim a, b 会漏）",
                 check("写错就不生效的坑",
                       all(all(p.strip().startswith(("html.no-anim ", "html.editing "))
                               for p in ln.split('{')[0].split(','))
                           for ln in style.splitlines()
                           if ln.startswith(("html.no-anim ", "html.editing "))), True)))

    print("\n② 冻结两帧：首页标题的光在动，背景/其它文字不动")
    ref_html = build("motion-ref.export.html")
    export(REF, ref_html)
    o = probe(ref_html, mutate=True, theme="light")
    f0, f1 = o["frames"][0], o["frames"][1]
    p0, p1 = pct(f0["pos"]), pct(f1["pos"])
    rows.append(("封面标题挂了光带动画", check("animationName", f0["name"], "mTextSweep")))
    rows.append(("background-clip:text", check("clip", f0["clip"], "text")))
    want_s = float(cover_dur(REF, THEMES))
    got_s = float((f0["dur"] or "0s").rstrip("s"))
    rows.append(("时长 = 框宽 / 速度（自适应）",
                 check("animationDuration（秒）", abs(got_s - want_s) < 0.2, True)))
    x0, x1 = band_x(f0["pos"]), band_x(f1["pos"])
    rows.append(("光带从左 → 右（按 CSS 公式算亮带中心）",
                 check("x 变大 & P 递减", bool(x0 is not None and x1 > x0 + 0.5 and p1 < p0), True)))
    rows.append(("封面标题保留自己的渐变", check("linear-gradient(120deg…", (f0["bg"] or "").startswith("linear-gradient(120deg"), True)))
    rows.append(("背景 image 仍是 none", check("slide background-image", f0["slideBgImage"], "none")))
    rows.append(("没有背景光斑层（::before content）", check("::before content", f0["beforeContent"], "none")))
    rows.append(("封面的副标/标签不挂光带", check("非标题文字 animationName", o["playStates"]["sideName"], "none")))
    rows.append(("其它页的文字不挂光带", check("非封面页 h2 animationName", o["playStates"]["otherName"], "none")))
    rows.append(("animation-direction = alternate", check("direction", o.get("dir"), "alternate")))
    pp = o.get("pingpong") or []
    if len(pp) == 4:
        p03, p07, p13, p17 = [pct(v) for v in pp]
        rows.append(("第一趟：左 → 右（P 递减）", check("0.3 > 0.7 相位", bool(p03 > p07), True)))
        rows.append(("第二趟：右 → 左（P 递增）", check("1.3 < 1.7 相位", bool(p13 < p17), True)))
    else:
        rows.append(("往返采样", check("pingpong 有 4 个采样点", len(pp), 4)))
    # 尾页（用 #末页 打开）也要在动
    last_no = len(json.loads(REF.read_text(encoding="utf-8"))["slides"])
    tl = probe(ref_html, last_slide=last_no)
    rows.append(("尾页激活时也在扫（thanks）",
                 check("尾页标题 animationName", (tl.get("frames") or [{}])[0].get("name"), "mTextSweep")))

    # 宽度自适应：把封面标题框宽砍到 1/3，导出后的 --m-glow-dur 也应变成 1/3 左右
    d_narrow = json.loads(REF.read_text(encoding="utf-8"))
    cover = next(s for s in d_narrow["slides"] if s.get("layout") == "title" or s.get("type") == "cover")
    for el in cover["elements"]:
        if el.get("classes") and any(c in ("h1", "h1-grad") for c in el["classes"]):
            el["frame"]["w"] = el["frame"]["w"] / 3.0
    narrow_deck = build("motion-narrow.hppt.json")
    narrow_deck.write_text(json.dumps(d_narrow, ensure_ascii=False), encoding="utf-8")
    narrow_css = export(narrow_deck, build("motion-narrow.export.html"))
    ds = re.search(r'\.e-s1-[a-z0-9]+\{--m-glow-dur:([0-9.]+)s;', narrow_css)
    narrow_val = float(ds.group(1)) if ds else None
    wide_val = got_s
    ratio = (narrow_val / wide_val) if (narrow_val and wide_val) else None
    rows.append(("宽度自适应：标题框宽砍到 1/3 → 时长也约 1/3",
                 check("窄/宽 时长比", bool(ratio and abs(ratio - 1 / 3) < 0.05), True)))

    print("\n③ 关得掉：html.no-anim / prefers-reduced-motion")
    rows.append(("no-anim 后两帧位移相同",
                 check("no-anim 冻结两帧", pct(o["noanim"][0]) == pct(o["noanim"][1]), True)))
    rm = probe(ref_html, extra_args=("--force-prefers-reduced-motion",))
    rows.append(("reduced-motion 下静止",
                 check("两帧位移相同", pct(rm["frames"][0]["pos"]) == pct(rm["frames"][1]["pos"]), True)))

    print("\n④ 切方案：参数跟着主题走")
    bt = o.get("byTheme", {})
    rows.append(("light 的光带更慢", check("light --m-glow-dur", bt.get("dur"), "18s")))
    rows.append(("光带颜色跟着方案变", check("light --m-glow-c1", bt.get("color"), "#0e7490")))

    print("\n⑤ 渐变标题：保留自己的渐变，只是让它流动")
    rows.append(("封面标题就是 h1-grad", check("title 元素 class 含 c-h1-grad", "c-h1-grad" in (o.get("titleClass") or ""), True)))
    rows.append(("渐变没有被光带替换", check("bg 仍是 120deg 渐变", (o["frames"][0]["bg"] or "").startswith("linear-gradient(120deg"), True)))

    print("\n⑥ deck 总开关：theme.motion = false")
    d = json.loads(DECK.read_text(encoding="utf-8"))
    d.setdefault("theme", {})["motion"] = False
    off_deck = build("motion-off.hppt.json")
    off_deck.write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
    off_html = build("motion-off.export.html")
    export(off_deck, off_html)
    off_style = re.search(r'<style id="theme-css">(.*?)</style>', off_html.read_text(encoding="utf-8"), re.S)
    off_style = off_style.group(1) if off_style else ""
    rows.append(("关掉后没有任何动效 CSS",
                 check("无 mTextSweep / m-shimmer / no-anim",
                       any(k in off_style for k in ["mTextSweep", "c-m-shimmer", "c-m-breathe", "html.no-anim",
                                                    "prefers-reduced-motion"]), False)))

    passed = sum(1 for _, ok in rows if ok)
    print(f"\n{passed}/{len(rows)} 通过 → bench/reports/report-motion.md")
    (report("report-motion.md")).write_text(
        "# 动效检查（文字光影 + m-* 内置类 + 四条闸门 + 背景不动）\n\n"
        f"## 结果：{passed} / {len(rows)} 通过\n\n"
        "| 检查项 | 结果 |\n| --- | --- |\n"
        + "".join(f"| {n} | {'✅' if ok else '❌'} |\n" for n, ok in rows),
        encoding="utf-8")
    return 0 if passed == len(rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
