//! JSON → HTML 渲染：预览、导出共用同一个渲染器和同一份 CSS，
//! 这样「所见即所得」由构造保证（A4 验证：导出与预览 0 像素差）。

use crate::model::{Deck, Element, Props, Slide};

// ───────────────────────────── 工具 ─────────────────────────────

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// 属性值专用转义：`esc` 只转 `& < >`，`alt="a\"b"` 会直接破属性 → 这里补上引号。
fn esc_attr(s: &str) -> String {
    esc(s).replace('"', "&quot;").replace('\'', "&#39;")
}

/// 占位框里的补充说明：有 alt 就带上（转义过）
pub(crate) fn miss_tail(alt: &str) -> String {
    let a = alt.trim();
    if a.is_empty() {
        String::new()
    } else {
        format!("<br>{}", esc_attr(a))
    }
}

/// 图片 `src` → 可直接放进 `<img src>` 的 data URI。
///
/// * `asset:<hash>` → 查 `deck.assets`（内容哈希 → data URI）
/// * `data:image/…` → 原样（Q3 允许的第二种形态）
/// * 其他 / 查不到 → `None`（调用方渲染占位框）
fn img_uri<'a>(deck: &'a Deck, src: &'a str) -> Option<&'a str> {
    let s = src.trim();
    if let Some(key) = s.strip_prefix("asset:") {
        return deck.assets.get(key).map(|v| &**v);
    }
    if s.starts_with("data:image/") {
        return Some(s);
    }
    None
}

fn n(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

// ───────────────────────────── CSS ─────────────────────────────

/// 主题变量：换主题只改这几个值
/// 预览壳运行时替换 `<style id="theme-css">` 用（与导出件同一份）
pub fn theme_css_for_preview(deck: &Deck) -> String {
    theme_css(deck)
}

fn theme_css(deck: &Deck) -> String {
    format!(
        ":root{{\n  --bg:{bg};--fg:{fg};--accent:{accent};--muted:{muted};\n  --font-heading:{fh};\n  --font-body:{fb};\n  --w:{w}px;--h:{h}px;\n}}\n",
        bg = deck.theme.colors.bg,
        fg = deck.theme.colors.fg,
        accent = deck.theme.colors.accent,
        muted = deck.theme.colors.muted,
        fh = crate::model::font_stack(&deck.theme.fonts.heading),
        fb = crate::model::font_stack(&deck.theme.fonts.body),
        w = n(deck.meta.w),
        h = n(deck.meta.h),
    ) + &vars_css(deck)
        + &palette_fallback_css(deck)
        + &light_css(deck)
        + &schemes_css(deck)
        + &motion_css(deck)
}

/// 各「外观方案」的变量覆盖：`html[data-theme="<id>"]{--bg:…;--card:…}`
/// 只写方案里给出来的键 —— 没写的自动继承 `:root`（基准主题）。
fn schemes_css(deck: &Deck) -> String {
    let mut out = String::new();
    for (id, _label, _deletable) in deck.scheme_list() {
        if id == "dark" || id == "light" {
            continue; // 这两个由 theme/theme.light 负责
        }
        let Some(sch) = deck.scheme(&id) else { continue };
        let mut d = String::new();
        for (var, value) in [
            ("--bg", &sch.colors.bg),
            ("--fg", &sch.colors.fg),
            ("--accent", &sch.colors.accent),
            ("--muted", &sch.colors.muted),
        ] {
            if let Some(v) = value {
                d.push_str(&format!("{var}:{v};"));
            }
        }
        if let Some(f) = &sch.fonts.heading {
            d.push_str(&format!("--font-heading:{};", crate::model::font_stack(f)));
        }
        if let Some(f) = &sch.fonts.body {
            d.push_str(&format!("--font-body:{};", crate::model::font_stack(f)));
        }
        for (k, v) in &sch.vars {
            d.push_str(&format!("--{k}:{v};"));
        }
        if !d.is_empty() {
            out.push_str(&format!("html[data-theme=\"{id}\"]{{{d}}}\n"));
        }
    }
    out
}

/// 动效 CSS：**光源缓慢斜扫**（`.slide::before`，整页一层，不碰元素）+ 两个内置类
/// （`m-shimmer` 文字渐变流动 / `m-breathe` 呼吸）+ 四条闸门。
///
/// - 参数全部来自主题的 `design.motion`（`themes.all.json`），写成 `--m-*` CSS 变量 +
///   `html[data-theme="<id>"]{…}` 覆盖 → 换方案时速度/颜色/强度自动跟着变；
/// - `deck.theme.motion = false`（或某主题 `design.motion.enabled = false`）时**一条都不发**；
/// - 颜色只引用 `var(--glow-1)` / `var(--hl-bg)` 这类主题变量，绝不写死 hex。
fn motion_css(deck: &Deck) -> String {
    if !deck.theme.motion {
        return String::new();
    }
    let num = |v: f32| format!("{}", n(v));
    let mut out = String::new();
    let mut any_text_glow = false;
    let mut cover_title_styles: Vec<(String, String)> = Vec::new();
    let mut any_bg_glow = false;
    let mut any_anim = false;

    // 每套主题的变量覆盖（含"这套不动"的显式关闭）
    for (id, _label, _del) in deck.scheme_list() {
        let Some(sch) = deck.scheme(&id) else { continue };
        let Some(m) = &sch.design.spec.motion else { continue };
        let mut d = String::new();
        // 两级开关统一走 Deck::motion_on：deck 的 theme.motion && 主题的 enabled
        if !deck.motion_on(&id) {
            out.push_str(&format!("html[data-theme=\"{id}\"] .slide::before{{content:none;animation:none;}}\n"));
            continue;
        }
        if !m.ease.is_empty() {
            d.push_str(&format!("--m-ease:{};", m.ease));
        }
        if let Some(g) = &m.glow {
            any_anim = true;
            if g.target.eq_ignore_ascii_case("background") {
                any_bg_glow = true;
            } else {
                any_text_glow = true;
                // 这套主题的封面标题是渐变还是纯色（`design.spec.title.style` → 兜底 `pages.cover.titleStyle`）
                let style = sch
                    .design
                    .spec
                    .title
                    .get("style")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        sch.design.spec.pages.as_ref().and_then(|p| p.cover.as_ref()).map(|c| c.title_style.clone())
                    })
                    .unwrap_or_default();
                cover_title_styles.push((id.clone(), style));
            }
            d.push_str(&format!(
                "--m-glow-dur:{dur}s;--m-glow-fx:{fx}%;--m-glow-fy:{fy}%;--m-glow-tx:{tx}%;--m-glow-ty:{ty}%;\
                 --m-glow-blur:{blur}px;--m-glow-opacity:{op};--m-glow-c1:{color};",
                dur = num(g.dur),
                fx = num(g.from_x),
                fy = num(g.from_y),
                tx = num(g.to_x),
                ty = num(g.to_y),
                blur = num(g.blur),
                op = num(g.opacity),
                color = g.color,
            ));
        } else {
            // 这套主题不配 glow → 光斑层直接不画（否则会留一个静止光斑）
            out.push_str(&format!("html[data-theme=\"{id}\"] .slide::before{{content:none;}}\n"));
        }
        if let Some(sh) = &m.shimmer {
            let size = sh.size.unwrap_or(260.0);
            if size > 0.0 {
                any_anim = true;
                d.push_str(&format!("--m-shimmer-dur:{}s;--m-shimmer-size:{}%;", num(sh.dur), num(size)));
            } else {
                d.push_str("--m-shimmer-dur:0s;");
            }
        }
        if let Some(br) = &m.breathe {
            any_anim = true;
            d.push_str(&format!(
                "--m-breathe-dur:{}s;--m-breathe-min:{};",
                num(br.dur),
                num(br.min.unwrap_or(0.88))
            ));
        }
        if !d.is_empty() {
            out.push_str(&format!("html[data-theme=\"{id}\"]{{{d}}}\n"));
        }
    }
    if !any_anim {
        return out;
    }

    // ── 光影：按主题的 `glow.target` 分流 ──
    //   text（默认）→ **只扫文字颜色**（背景不动）；background → 整页光斑（`.slide::before`）
    if any_bg_glow {
        out.push_str(
            "@keyframes mGlowDiag{from{transform:translate3d(var(--m-glow-fx,-22%),var(--m-glow-fy,-26%),0)}\
             to{transform:translate3d(var(--m-glow-tx,58%),var(--m-glow-ty,46%),0)}}\n",
        );
    }
    if any_text_glow {
        // **只给首页（封面）的标题**：`data-type="cover"` 那一页的 `.c-h1`；其它文字一律不动。
        // 按主题的「封面标题样式」分流（纯色主题用光带；渐变主题让它自己的渐变流动）：
        //   · solid 主题（light / jbf-blue）：不论有没有 h1-grad 类，都盖一层 currentColor+主题色光带；
        //   · grad 主题（dark / jbf-dark）：h1-grad 标题只动它自己的渐变色（不重写 background-image），
        //     没有 h1-grad 的普通纯色标题才加光带。
        let band = "background-image:linear-gradient(90deg,currentColor 0%,currentColor 36%,\
                    var(--m-glow-c1,var(--accent)) 50%,currentColor 64%,currentColor 100%);\
                    background-size:300% 100%;-webkit-background-clip:text;background-clip:text;\
                    -webkit-text-fill-color:transparent;\
                    animation:mTextSweep var(--m-glow-dur,16s) linear infinite alternate;";
        let flow = "background-size:300% 100%;animation:mTextSweep var(--m-glow-dur,16s) linear infinite alternate;";
        // ⚠️ background-position 的百分比越大 → 背景图越往左偏（偏移 = (容器-图宽)×P），
        // 所以「亮带从左扫到右」必须是 95% → 5%（递减）；写成 -150% → 250% 会变成从右往左
        out.push_str("@keyframes mTextSweep{from{background-position:95% 0}to{background-position:5% 0}}\n");
        // 首页（cover）与尾页（thanks）的标题都加；`alternate` → 左→右，再右→左，循环
        for (id, style) in &cover_title_styles {
            for page in ["cover", "thanks"] {
                let sc = format!("html[data-theme=\"{id}\"] .slide.active[data-type=\"{page}\"]");
                if style == "solid" {
                    out.push_str(&format!("{sc} .c-h1 > .tx > span{{{band}}}\n"));
                } else {
                    out.push_str(&format!("{sc} .c-h1-grad > .tx > span{{{flow}}}\n"));
                    out.push_str(&format!("{sc} .c-h1:not(.c-h1-grad) > .tx > span{{{band}}}\n"));
                }
            }
        }
    }
    if any_bg_glow {
        out.push_str(
            "html .slide::before{content:\"\";position:absolute;left:0;top:0;width:70%;height:80%;\
             background:radial-gradient(closest-side,var(--m-glow-c1,var(--accent)),transparent 72%);\
             filter:blur(var(--m-glow-blur,36px));opacity:var(--m-glow-opacity,.9);pointer-events:none;\
             transform:translate3d(var(--m-glow-fx,-22%),var(--m-glow-fy,-26%),0);\
             animation:mGlowDiag var(--m-glow-dur,14s) var(--m-ease,ease-in-out) infinite alternate;will-change:transform;}\n",
        );
        // 只有配了 background 目标的主题才画光斑；text 目标的主题把光斑层关掉
        out.push_str("html[data-theme=\"dark\"] .slide::before{content:none;}\n");
        out.push_str("html[data-theme=\"light\"] .slide::before{content:none;}\n");
        out.push_str("html[data-theme=\"jbf-blue\"] .slide::before{content:none;}\n");
        out.push_str("html[data-theme=\"jbf-dark\"] .slide::before{content:none;}\n");
    }

    // ── 内置类 m-shimmer（文字渐变流动，h1-grad 那种背景裁剪文字） ──
    out.push_str(
        ".c-m-shimmer{background-size:var(--m-shimmer-size,260%) 100%;\
         animation:mTextFlow var(--m-shimmer-dur,6s) linear infinite;}\n\
         .c-m-shimmer > .tx > span{background-size:var(--m-shimmer-size,260%) 100%;\
         animation:mTextFlow var(--m-shimmer-dur,6s) linear infinite;}\n\
         @keyframes mTextFlow{from{background-position:200% 50%}to{background-position:0% 50%}}\n",
    );
    // ── 内置类 m-breathe（呼吸） ──
    out.push_str(
        ".c-m-breathe{animation:mBreathe var(--m-breathe-dur,6s) var(--m-ease,ease-in-out) infinite alternate;}\n\
         @keyframes mBreathe{from{opacity:var(--m-breathe-min,.88)}to{opacity:1}}\n",
    );

    // ── 四条硬闸门：减少动效 / 打印 / 非当前页 / 编辑态 + 手动总开关 no-anim ──
    // 每条选择器都要**逐个**加前缀：`html.editing a, b` 只给 a 加了前缀，b 会变成无条件命中（踩过）
    const SELS: [&str; 11] = [
        ".slide::before",
        ".slide.active[data-type=\"cover\"] .c-h1 > .tx > span",
        ".slide.active[data-type=\"cover\"] .c-h1:not(.c-h1-grad) > .tx > span",
        ".slide.active[data-type=\"cover\"] .c-h1-grad > .tx > span",
        ".slide.active[data-type=\"thanks\"] .c-h1 > .tx > span",
        ".slide.active[data-type=\"thanks\"] .c-h1:not(.c-h1-grad) > .tx > span",
        ".slide.active[data-type=\"thanks\"] .c-h1-grad > .tx > span",
        ".c-m-shimmer",
        ".c-m-shimmer > .tx > span",
        ".c-m-breathe",
        ".c-m-breathe",
    ];
    let scoped = |prefix: &str| -> String {
        SELS.iter()
            .map(|s| if prefix.is_empty() { (*s).to_string() } else { format!("{prefix} {s}") })
            .collect::<Vec<_>>()
            .join(",")
    };
    let all = scoped("");
    // ① 非当前页暂停 ② 编辑态暂停 ③ 手动 no-anim ④ 减少动效 ⑤ 打印静态
    out.push_str(&format!(
        ".slide:not(.active)::before,.slide:not(.active) .c-m-shimmer,.slide:not(.active) .c-m-shimmer > .tx > span,\
         .slide:not(.active) .c-m-breathe{{animation-play-state:paused!important;}}\n\
         {editing}{{animation-play-state:paused!important;}}\n\
         {noanim}{{animation:none!important;}}\n\
         @media (prefers-reduced-motion: reduce){{{all}{{animation:none!important;}}}}\n\
         @media print{{{all}{{animation:none!important;transition:none!important;}}}}\n",
        editing = scoped("html.editing"),
        noanim = scoped("html.no-anim"),
        all = all,
    ));
    out
}

/// 方案的「命名样式覆盖」规则（每页内联，跟在 `.c-*` 之后）：
/// `html[data-theme="<id>"] .c-<class>{…}` —— 特异度更高，压过基准的 `.c-<class>`。
/// 渐变文字类（`background-clip:text`）的绘制属性挂在 `.tx > span` 上，所以两个选择器都发。
fn scheme_style_rules(deck: &Deck) -> String {
    let mut out = String::new();
    for (id, _label, _deletable) in deck.scheme_list() {
        let Some(sch) = deck.scheme(&id) else { continue };
        for (class, decls) in &sch.styles {
            if decls.is_empty() {
                continue;
            }
            let body: String = decls.iter().map(|(k, v)| decl_of(k, v)).collect();
            out.push_str(&format!("html[data-theme=\"{id}\"] .c-{class}{{{body}}}"));
            // 基准类（deck.styles 或内置 `h1-grad`）是「渐变文字」时，绘制属实在 `.tx > span` 上，
            // 覆盖必须连 span 一起发 —— 否则把 `h1-grad` 改成纯色的方案（如 jbf-blue）压不住渐变
            let base = deck
                .styles
                .get(class)
                .cloned()
                .or_else(|| crate::model::builtin_styles().get(class).cloned());
            if let Some(base) = base {
                if is_text_gradient(&base) {
                    out.push_str(&format!(
                        "html[data-theme=\"{id}\"] .c-{class} > .tx > span{{{body}}}"
                    ));
                }
            }
        }
    }
    out
}

/// 装饰性色板（chrome / 卡片 / 高亮用）的兜底：
/// 只有 deck 没定义这些键时才补，值取 `themes.all.json` 的 `base.dark.vars`
/// （key 清单见 `model::THEME_VAR_KEYS`）。好处：最小 deck（只填 bg/fg/accent/muted）
/// 也有像样的卡片与 chrome 颜色；定义了自己的 `--card` 等的 deck 不受影响。
fn palette_decl(deck: &Deck, palette: &std::collections::BTreeMap<String, String>, light: bool) -> String {
    // 声明顺序跟着代码里的 key 清单走（`model::THEME_VAR_KEYS`），清单以外的键按字典序追加
    let mut keys: Vec<&str> = crate::model::THEME_VAR_KEYS.to_vec();
    for k in palette.keys() {
        if !keys.contains(&k.as_str()) {
            keys.push(k);
        }
    }
    let mut decl = String::new();
    for k in keys {
        let Some(v) = palette.get(k) else { continue };
        let defined = deck.theme.vars.contains_key(k)
            || (light && deck.theme.light.vars.contains_key(k));
        if !defined {
            decl.push_str(&format!("--{k}:{v};"));
        }
    }
    decl
}

fn palette_fallback_css(deck: &Deck) -> String {
    let d = palette_decl(deck, &crate::model::themes().base.dark.vars, false);
    if d.is_empty() {
        String::new()
    } else {
        format!(":root{{{d}}}\n")
    }
}

/// 额外主题变量：`--name:value;`（放进 :root，和内置 4 色一起）
fn vars_css(deck: &Deck) -> String {
    if deck.theme.vars.is_empty() {
        return String::new();
    }
    let mut s = String::from(":root{");
    for (k, v) in &deck.theme.vars {
        s.push_str(&format!("--{}:{};", k, v));
    }
    s.push_str("}\n");
    s
}

/// 亮色盘：`base.light` 的 4 色 + 6 变量，deck 的 `theme.light.{bg,fg,accent,muted}` / `light.vars` 逐键覆盖。
/// 永远输出（亮色是 `themes.all.json` 里一套完整的盘，不再要求 deck 先写 `theme.light`）。
fn light_css(deck: &Deck) -> String {
    let base = &crate::model::themes().base.light;
    let l = &deck.theme.light;
    let pick = |b: &str, o: &Option<String>| o.clone().unwrap_or_else(|| b.to_string());
    let mut decl = format!(
        "--bg:{};--fg:{};--accent:{};--muted:{};",
        pick(&base.colors.bg, &l.bg),
        pick(&base.colors.fg, &l.fg),
        pick(&base.colors.accent, &l.accent),
        pick(&base.colors.muted, &l.muted),
    );
    decl.push_str(&palette_decl(deck, &base.vars, true));
    for (k, v) in &l.vars {
        decl.push_str(&format!("--{}:{};", k, v));
    }
    format!("html[data-theme=\"light\"]{{{decl}}}\n")
}

/// 幻灯片本身的基础样式（预览与导出完全共用）
const BASE_CSS: &str = r#"*{box-sizing:border-box}
html,body{margin:0;padding:0}
.stage{position:relative;width:var(--w);height:var(--h);overflow:hidden;background:var(--bg);color:var(--fg);font-family:var(--font-body);}
.el{position:absolute;}
/* 文本块在框内垂直居中：框高通常按多行/内边距给足，行高只有 1.2，
   不居中时文字会贴在框顶（pill/tag 看起来上偏）。 */
.el-text{white-space:pre-wrap;line-height:1.2;display:flex;flex-direction:column;justify-content:center;}
.el-table table{width:100%;border-collapse:collapse;font:inherit;}
.el-table th,.el-table td{text-align:left;padding:10px 14px;border-bottom:1px solid rgba(148,163,184,.2);}
.el-table th{color:var(--accent);font-weight:700;font-size:.92em;letter-spacing:.02em;}
.el-table thead tr{background:var(--hl-bg,rgba(148,163,184,.10));}
.el-table tbody tr.odd{background:rgba(148,163,184,.06);}
.el-table tbody tr:last-child td{border-bottom:0;}
/* 图片：外层 div 负责几何/圆角/裁剪，img 负责填充；pointer-events:none 让命中落在 .el 上
   （否则悬停/点击/拖拽的命中测试会被 img 拦住）；-webkit-user-drag:none 避免按住图片
   触发原生 HTML5 拖拽把编辑器的 mousedown 拖动手势打断。 */
.el-image{overflow:hidden;}
/* 动画 SVG（SMIL）内联进 DOM 时要的样式：撑满、不吃鼠标（命中仍落在 .el 上）。
   !important：SVG 文件自己可能带 style="width:1080px"，不能让它盖掉装框尺寸。 */
.el-image>svg{width:100%!important;height:100%!important;display:block;pointer-events:none;border-radius:inherit;}
.el-image>img{width:100%;height:100%;display:block;border-radius:inherit;
  object-fit:var(--img-fit,contain);object-position:var(--img-pos,50% 50%);
  pointer-events:none;user-select:none;-webkit-user-drag:none;}
/* 图片缺失/超预算时的占位框（不崩、不空白） */
.el-image-miss{display:flex;align-items:center;justify-content:center;
  border:1px dashed var(--line,rgba(148,163,184,.45));border-radius:inherit;
  color:var(--muted,#94a3b8);font:12px/1.4 var(--font-body,sans-serif);
  text-align:center;padding:8px;overflow:hidden;}
"#;

const PREVIEW_CSS: &str = r#"html,body{height:100%;overflow:hidden;background:var(--bg,#0b1220);}
#fit{position:absolute;left:0;top:0;transform-origin:0 0;}
"#;

// ───────────────────────────── 元素 / 幻灯片 ─────────────────────────────

/// 防止 CSS 里出现 `</style>` 提前结束标签
fn safe_css(css: &str) -> String {
    css.replace("</style", "<\\/style")
}

/// 把元素 id 变成合法的 CSS 类名（`s1-e1` → `s1-e1`）
fn css_class(id: &str) -> String {
    id.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}

/// 表格 HTML：`header` 非空则作 `<thead>`，`stripe` 给偶数行加 class
fn table_html(header: &[String], rows: &[Vec<String>], stripe: bool) -> String {
    let mut h = String::from("<table>");
    if !header.is_empty() {
        h.push_str("<thead><tr>");
        for c in header {
            h.push_str(&format!("<th>{}</th>", esc(c)));
        }
        h.push_str("</tr></thead>");
    }
    h.push_str("<tbody>");
    for (i, row) in rows.iter().enumerate() {
        h.push_str(if stripe && i % 2 == 1 {
            "<tr class=\"odd\">"
        } else {
            "<tr>"
        });
        for c in row {
            h.push_str(&format!("<td>{}</td>", esc(c)));
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table>");
    h
}

/// 元素的「props 规则」：几何（frame）+ 类型化属性
fn props_decls(el: &Element) -> String {
    let f = &el.frame;
    let mut decl = format!(
        "left:{}px;top:{}px;width:{}px;height:{}px;",
        n(f.x),
        n(f.y),
        n(f.w),
        n(f.h)
    );
    if f.rot != 0.0 {
        decl.push_str(&format!("transform:rotate({}deg);", n(f.rot)));
    }
    match &el.props {
        Props::Text {
            size,
            weight,
            color,
            align,
            ..
        } => decl.push_str(&format!(
            "font-size:{}px;font-weight:{};color:{};text-align:{};",
            n(*size),
            weight,
            color,
            align
        )),
        Props::Shape { fill, radius } => decl.push_str(&format!(
            "background:{};border-radius:{}px;",
            fill,
            n(*radius)
        )),
        Props::Table { size, .. } => decl.push_str(&format!("font-size:{}px;", n(*size))),
        // 图片：只写两个 CSS 变量（规则在 BASE_CSS 里），圆角走 border-radius
        Props::Image {
            fit, radius, pos, ..
        } => decl.push_str(&format!(
            "border-radius:{}px;--img-fit:{};--img-pos:{};",
            n(*radius),
            fit,
            pos
        )),
    }
    decl
}

/// 元素的「元素级 CSS 规则」（Element.style）
/// 单条 CSS 声明 `k:v;`；`font-family` 统一补降级链（`model::font_stack`）
fn decl_of(k: &str, v: &str) -> String {
    if k.trim().eq_ignore_ascii_case("font-family") {
        format!("{k}:{};", crate::model::font_stack(v))
    } else {
        format!("{k}:{v};")
    }
}

fn style_decls(el: &Element) -> String {
    el.style
        .iter()
        .map(|(k, v)| decl_of(k, v))
        .collect::<String>()
}

/// 命名样式（class）规则：`.c-card{…}`
fn class_decls(map: &crate::model::StyleMap) -> String {
    map.iter().map(|(k, v)| decl_of(k, v)).collect::<String>()
}

/// 这个样式类是不是「渐变文字」（`background-clip:text`）？
fn is_text_gradient(map: &crate::model::StyleMap) -> bool {
    map.iter().any(|(k, v)| {
        let k = k.trim().to_ascii_lowercase();
        (k == "background-clip" || k == "-webkit-background-clip")
            && v.trim().eq_ignore_ascii_case("text")
    })
}

/// 渐变文字类的规则：`background/background-clip/color` 下沉到内层 `> span`
/// （这样渐变盒宽 = 文字宽，尾段颜色不会被铺到元素框右侧的空白里），
/// 并补齐 Safari 需要的 `-webkit-background-clip` / `-webkit-text-fill-color`。
/// 返回 (元素本身规则, span 规则)。
fn gradient_class_decls(map: &crate::model::StyleMap) -> (String, String) {
    let paint = |k: &str| {
        let k = k.trim().to_ascii_lowercase();
        matches!(
            k.as_str(),
            "background"
                | "background-clip"
                | "-webkit-background-clip"
                | "color"
                | "-webkit-text-fill-color"
        )
    };
    let mut own = String::new();
    let mut span = String::new();
    for (k, v) in map {
        if paint(k) {
            span.push_str(&decl_of(k, v));
        } else {
            own.push_str(&decl_of(k, v));
        }
    }
    // `-webkit-background-clip` 由 webkit_prefix_css 统一补（这里不重复写）；
    // `-webkit-text-fill-color` 只有 webkit 形式，必须手写。
    let low = span.to_ascii_lowercase();
    if !low.contains("-webkit-text-fill-color:") {
        span.push_str("-webkit-text-fill-color:transparent;");
    }
    (own, span)
}

/// 这个元素是不是「封面标题」（挂 `h1` 或 `h1-grad` 的文本元素）
fn is_cover_title_el(el: &Element) -> bool {
    matches!(el.props, Props::Text { .. })
        && el.classes.iter().any(|c| c == "h1" || c == "h1-grad")
}

/// 封面标题的文字光带时长：**速度固定（px/秒）、时长随宽度自适应** —— `dur = 标题框宽 / speed`（clamp 5–40s）。
/// 主题没配 `speed` 时退回 `glow.dur`。
fn cover_title_duration(deck: &Deck, slide: &Slide) -> Option<String> {
    let sch = deck.scheme(&deck.default_scheme())?;
    let g = sch.design.spec.motion.as_ref()?.glow.clone()?;
    let w = slide
        .elements
        .iter()
        .find(|e| is_cover_title_el(e))
        .map(|e| e.frame.w)?;
    let dur = match g.speed {
        Some(sp) if sp > 1.0 => (w / sp).clamp(5.0, 40.0),
        _ => g.dur,
    };
    Some(format!("{}s", n(dur)))
}

fn element_div(
    el: &Element,
    deck: &Deck,
    fold_by: Option<(&str, bool)>,
    extra_class: &str,
    budget: &mut usize,
) -> String {
    let cls = css_class(&el.id);
    let (kind_class, kind_name, body) = match &el.props {
        // 文字内容包一层 <span>：`background-clip:text` 的渐变要画在**文字宽度**的盒子上，
        // 否则渐变按元素框（1162px）铺开，尾段颜色落在文字之外（violet 看不见）
        // 两层 <span>：`.el-text` 是 flex 容器（垂直居中），直接子元素会被**块化**成整宽，
        // 于是 `.tx` 承担 flex item，内层 span 保持 inline → 宽度 = 文字宽度，
        // 渐变文字（background-clip:text）的尾段颜色才不会落到元素框右侧的空白里
        Props::Text { text, .. } => (
            "el-text",
            "text",
            format!("<span class=\"tx\"><span>{}</span></span>", esc(text)),
        ),
        Props::Shape { .. } => ("el-shape", "shape", String::new()),
        // 图片：`asset:<hash>` 查 deck.assets；`data:` 原样。查不到 / 超预算 → 占位框。
        // 单页累计超 `IMG_PAGE_BUDGET`（12MB）时，后续图片不再内联（不静默产出巨无霸 HTML）。
        Props::Image { src, alt, fit, .. } => {
            // 动画 SVG（SMIL）必须内联进 DOM：WebKit 在 URL 加载的文档里不跑 `<img>` 里的 SVG 动画
            // （③ 预览就是 URL 加载的文档 → 以前会「导入后不播」）。清洗不过就退回 `<img>`。
            let inlined = img_uri(deck, src).and_then(|uri| {
                let text = crate::image::data_uri_text(uri)?;
                if !crate::image::svg_is_animated(&text) {
                    return None;
                }
                let pfx = format!("e-{}-", css_class(&el.id));
                crate::image::inline_svg(&text, &pfx, fit, alt)
            });
            let body = match img_uri(deck, src) {
                _ if inlined.is_some() => {
                    let svg = inlined.unwrap_or_default();
                    if svg.len() <= *budget {
                        *budget -= svg.len();
                        svg
                    } else {
                        "<div class=\"el-image-miss\">图片过大，已跳过渲染（超出单页 12 MB 预算）</div>".into()
                    }
                }
                Some(uri) if uri.len() <= *budget => {
                    *budget -= uri.len();
                    format!(
                        "<img src=\"{}\" alt=\"{}\" draggable=\"false\" decoding=\"async\">",
                        uri,
                        esc_attr(alt)
                    )
                }
                Some(_) => format!(
                    "<div class=\"el-image-miss\">图片过大，已跳过渲染（超出单页 12 MB 预算）{}</div>",
                    miss_tail(alt)
                ),
                None => format!(
                    "<div class=\"el-image-miss\">图片缺失{}</div>",
                    miss_tail(alt)
                ),
            };
            ("el-image", "image", body)
        }
        Props::Table {
            header,
            rows,
            stripe,
            ..
        } => ("el-table", "table", table_html(header, rows, *stripe)),
    };
    let classes = el
        .classes
        .iter()
        .map(|c| format!(" c-{c}"))
        .collect::<String>()
        + extra_class;
    let mut extra = String::new();
    if el.step > 0 {
        extra.push_str(&format!(" data-step=\"{}\"", el.step));
    }
    if el.focusable {
        extra.push_str(" data-focusable=\"1\"");
    }
    let eff = el.step_effect.trim();
    if !eff.is_empty() {
        extra.push_str(&format!(" data-step-effect=\"{}\"", esc(eff)));
    }
    if !el.focus_group.trim().is_empty() {
        extra.push_str(&format!(" data-group=\"{}\"", esc(el.focus_group.trim())));
    }
    if !el.hover_group.trim().is_empty() {
        extra.push_str(&format!(
            " data-hover-group=\"{}\"",
            esc(el.hover_group.trim())
        ));
    }
    if let Some(act) = &el.action {
        match act {
            crate::model::Action::Focus => extra.push_str(" data-action=\"focus\""),
            crate::model::Action::Goto { slide } => extra.push_str(&format!(
                " data-action=\"goto\" data-goto=\"{}\"",
                esc(slide)
            )),
            crate::model::Action::Toggle { target } => extra.push_str(&format!(
                " data-action=\"toggle\" data-target=\"{}\"",
                esc(target)
            )),
        }
    }
    if let Some(f) = &el.foldable {
        extra.push_str(&format!(
            " data-fold=\"{}\", data-fold-open=\"{}\", data-more=\"{}\", data-less=\"{}\"",
            esc(&f.targets.join(",")),
            if f.expanded { "1" } else { "0" },
            esc(&f.more),
            esc(&f.less)
        ));
    }
    let mut fold_attr = String::new();
    if let Some((tid, hidden)) = fold_by {
        fold_attr.push_str(&format!(
            " data-fold-by=\"{}\"{}",
            esc(tid),
            if hidden { " data-fold-hidden=\"1\"" } else { "" }
        ));
    }
    let hidden_class = match fold_by {
        Some((_, true)) => "fold-hidden ",
        _ => "",
    };
    format!(
        "<div class=\"el {hidden_class}{kind_class} e-{cls}{classes}\" data-id=\"{id}\" data-type=\"{kind_name}\"{fold_attr}{extra}>{body}</div>\n",
        id = esc(&el.id),
    )
}

/// 一页的规范 HTML。
///
/// 规则顺序（决定权重，都是单个类选择器 = 同等特异度，后写者赢）：
///   1. `.e-{id}`  props 规则（frame + 类型化属性）
///   2. `.c-{name}` 命名的样式类（`deck.styles`，字典序）
///   3. `.e-{id}`  元素级 `style` 规则
/// 也就是：**props < 类 < 元素 style**；随便写的用户 CSS（`#user-css`）排最后，能压过全部。
pub fn slide_html(deck: &Deck, slide: &Slide) -> String {
    let mut rules = String::new();
    // 单页图片内联字节预算（超出则渲染占位框 + 状态栏警告，见 element_div）
    let mut budget = crate::model::IMG_PAGE_BUDGET;
    // 封面标题的文字光带：速度固定（px/s）、时长按「标题框宽」自适应 → 标题越宽越慢
    // 首页（cover）与尾页（thanks）的标题都有文字光带 → 都按框宽算时长
    let cover_dur = if matches!(slide.eff_type(), "cover" | "thanks") {
        cover_title_duration(deck, slide)
    } else {
        None
    };
    for el in &slide.elements {
        let extra = match &cover_dur {
            Some(d) if is_cover_title_el(el) => format!("--m-glow-dur:{d};"),
            _ => String::new(),
        };
        rules.push_str(&format!(".e-{}{{{}{}}}", css_class(&el.id), extra, props_decls(el)));
    }
    // 内置标题类 `.c-h1`–`.c-h5`（主题 `theme.headings` + 内置默认），排在 deck.styles 之前：
    // 同名类由 deck.styles / scheme.styles 继续覆盖，未写的属性照旧继承主题默认。
    for level in crate::model::HEADING_LEVELS {
        let map = deck.heading_style(level);
        if !map.is_empty() {
            rules.push_str(&format!(".c-{level}{{{}}}", class_decls(&map)));
        }
    }
    // 内置命名样式类（`h1-grad` = 主标题渐变，端点走 `--fg/--accent/--violet`）：
    // 排在 headings 之后、deck.styles 之前 —— deck / 方案可以用同名类覆盖它
    for (name, map) in crate::model::builtin_styles() {
        if map.is_empty() {
            continue;
        }
        if is_text_gradient(&map) {
            let (own, span) = gradient_class_decls(&map);
            if !own.is_empty() {
                rules.push_str(&format!(".c-{name}{{{own}}}"));
            }
            rules.push_str(&format!(".c-{name} > .tx > span{{{span}}}"));
        } else {
            rules.push_str(&format!(".c-{name}{{{}}}", class_decls(&map)));
        }
    }
    for (name, map) in &deck.styles {
        if map.is_empty() {
            continue;
        }
        if is_text_gradient(map) {
            let (own, span) = gradient_class_decls(map);
            if !own.is_empty() {
                rules.push_str(&format!(".c-{name}{{{own}}}"));
            }
            rules.push_str(&format!(".c-{name} > .tx > span{{{span}}}"));
        } else {
            rules.push_str(&format!(".c-{name}{{{}}}", class_decls(map)));
        }
    }
    for el in &slide.elements {
        let mut d = style_decls(el);
        // 交互态过渡（S5）
        if let Some(st) = &el.states {
            if let Some(t) = &el.transition {
                let mut props: Vec<String> = t.properties.clone();
                if props.is_empty() {
                    let mut keys: Vec<&String> = st.hover.keys().chain(st.active.keys()).collect();
                    keys.sort();
                    keys.dedup();
                    props = keys.into_iter().cloned().collect();
                }
                if !props.is_empty() {
                    let list = props
                        .iter()
                        .map(|p| format!("{p} {}ms {}", t.duration, t.easing))
                        .collect::<Vec<_>>()
                        .join(",");
                    d.push_str(&format!("transition:{list};"));
                }
            }
        }
        if !d.is_empty() {
            rules.push_str(&format!(".e-{}{{{d}}}", css_class(&el.id)));
        }
        // :hover / :active
        if let Some(st) = &el.states {
            let cls = css_class(&el.id);
            if !st.hover.is_empty() {
                let d: String = st
                    .hover
                    .iter()
                    .map(|(k, v)| decl_of(k, v))
                    .collect();
                // 自己 hover：`.e-x:hover`
                // 同 hoverGroup 的成员 hover 也算（扁平模型里“文字压在卡片上”靠它把两组元素绑一起）：
                //   `.stage:has(.e-a:hover, .e-b:hover) .e-x{…}`
                let mut sel = format!(".e-{cls}:hover");
                let g = el.hover_group.trim();
                if !g.is_empty() {
                    let mut members: Vec<String> = slide
                        .elements
                        .iter()
                        .filter(|e| e.hover_group.trim() == g)
                        .map(|e| format!(".e-{}", css_class(&e.id)))
                        .collect();
                    if members.len() > 1 {
                        members.sort();
                        members.dedup();
                        for m in &members {
                            sel.push_str(&format!(",.stage:has({m}:hover) .e-{cls}"));
                        }
                    }
                }
                rules.push_str(&format!("{sel}{{{d}}}"));
            }
            if !st.active.is_empty() {
                let d: String = st
                    .active
                    .iter()
                    .map(|(k, v)| decl_of(k, v))
                    .collect();
                rules.push_str(&format!(".e-{cls}.active{{{d}}}"));
            }
        }
    }

    // 方案样式覆盖放最后（`html[data-theme=…] .c-x` 特异度更高，顺序只是可读性）
    rules.push_str(&scheme_style_rules(deck));
    let rules = webkit_prefix_css(&rules);
    let mut out = format!(
        "<section class=\"stage slide\" data-slide-id=\"{}\" data-layout=\"{}\" data-type=\"{}\" data-title=\"{}\">\n<style>{rules}</style>\n",
        esc(&slide.id),
        esc(&slide.layout),
        esc(slide.eff_type()),
        esc(&slide.eff_name())
    );
    // 步骤模式 / 聚光灯（放在 data-* 上，导出壳 JS 读）
    let mode = slide.step_mode.trim();
    if !mode.is_empty() && mode != "none" {
        let insert = format!(" data-step-mode=\"{mode}\"");
        out = out.replacen(">", &format!("{insert}>"), 1);
    }
    if slide.spotlight {
        out = out.replacen(">", " data-spotlight=\"1\">", 1);
    }
    // 折叠：找出每个元素被哪个 foldable 指着，以及初始是否收起
    let fold_of = |id: &str| -> Option<(&str, bool)> {
        slide.elements.iter().find_map(|t| {
            t.foldable.as_ref().and_then(|f| {
                if f.targets.iter().any(|x| x == id) {
                    Some((t.id.as_str(), !f.expanded))
                } else {
                    None
                }
            })
        })
    };

    for el in &slide.elements {
        out.push_str(&element_div(el, deck, fold_of(&el.id), "", &mut budget));
    }
    out.push_str("</section>\n");
    out
}

// ─────────────────────────── CSS 兼容性：-webkit- 前缀 ───────────────────────────

/// 需要 `-webkit-` 前缀的属性（现代 Safari 仍需要 + 老版本 WebKit 才认的那批）。
/// 已有 webkit 专有属性（`-webkit-text-fill-color` / `-webkit-line-clamp` 等）本来就只有 webkit 形式，不含在内。
/// flex 家族故意不做：2009 版 `-webkit-box-flex` 语义不同，现代 Safari 已支持无前缀写法。
const WEBKIT_PREFIXED: &[&str] = &[
    // 变换 / 过渡 / 动画
    "transform",
    "transform-origin",
    "transform-style",
    "transition",
    "transition-property",
    "transition-duration",
    "transition-timing-function",
    "transition-delay",
    "animation",
    "animation-name",
    "animation-duration",
    "animation-timing-function",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
    "backface-visibility",
    "perspective",
    "perspective-origin",
    // 毛玻璃 / 滤镜 / 裁剪
    "backdrop-filter",
    "filter",
    "clip-path",
    "mask",
    "mask-image",
    "mask-size",
    "mask-repeat",
    "mask-position",
    "mask-clip",
    "mask-origin",
    "mask-composite",
    "mask-mode",
    // 文字与背景
    "background-clip",
    "background-size",
    "background-origin",
    "line-clamp",
    "text-size-adjust",
    // 交互 / 形状
    "user-select",
    "appearance",
    "box-sizing",
    "box-shadow",
    "border-radius",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
];

/// 把一段 CSS 里的上述属性都复制一份 `-webkit-` 版本（原声明保留在后，标准写法永远生效）。
///
/// 只处理**声明块**（`{…}` 里最内层的那层），注释、选择器、@规则、自定义属性 `--x` 原样保留；
/// 声明按 `;` 切分时会跳过引号与括号里的分号（`content:"a;b"` / `url(a;b)` 不会被切坏）。
pub fn webkit_prefix_css(css: &str) -> String {
    if css.is_empty() || !css.contains('{') {
        return css.to_string();
    }
    let mut out = String::with_capacity(css.len() + css.len() / 8);
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open + 1]);
        rest = &rest[open + 1..];
        // 找配对的 `}`（考虑嵌套）
        let mut depth = 1usize;
        let mut end = rest.len();
        for (i, ch) in rest.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let inner = &rest[..end];
        if inner.contains('{') {
            out.push_str(&webkit_prefix_css(inner)); // @media / @keyframes 等，递归进去
        } else {
            out.push_str(&webkit_prefix_decls(inner));
        }
        out.push('}');
        if end >= rest.len() {
            rest = "";
            break;
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// 给一个声明块的内容加前缀（`;` 分隔，注意引号/括号内的 `;` 不算分隔符）
fn webkit_prefix_decls(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len() + 32);
    // 本块里已经写过的 `-webkit-xxx`（避免重复；也让函数幂等：跑两遍结果一样）
    let mut emitted: Vec<String> = Vec::new();
    let pieces: Vec<String> = split_decls(inner)
        .iter()
        .map(|p| p.trim().to_string())
        .filter(|d| !d.is_empty())
        .collect();
    for decl in &pieces {
        if let Some(colon) = decl.find(':') {
            let prop = decl[..colon].trim().to_ascii_lowercase();
            if prop.starts_with("-webkit-") {
                emitted.push(decl.to_ascii_lowercase());
            }
        }
    }
    for decl in &pieces {
        if let Some(colon) = decl.find(':') {
            let prop = decl[..colon].trim().to_ascii_lowercase();
            if !prop.starts_with("-webkit-") && WEBKIT_PREFIXED.contains(&prop.as_str()) {
                let candidate = format!("-webkit-{}", decl.to_ascii_lowercase());
                if !emitted.iter().any(|e| e == &candidate) {
                    out.push_str("-webkit-");
                    out.push_str(decl);
                    out.push(';');
                }
            }
        }
        out.push_str(decl);
        out.push(';');
    }
    out
}

/// 按顶层 `;` 切声明（跳过引号 / 括号内的 `;`）
fn split_decls(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut paren = 0i32;
    for (i, ch) in inner.char_indices() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"') | (None, '\'') => quote = Some(ch),
            (None, '(') => paren += 1,
            (None, ')') => paren -= 1,
            (None, ';') if paren <= 0 => {
                out.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < inner.len() {
        out.push(&inner[start..]);
    }
    out
}

fn head(
    deck: &Deck,
    title: &str,
    extra_css: &str,
    boot_script: Option<&str>,
    mode: &str,
) -> String {
    format!(
        "<!doctype html>\n<html lang=\"zh-CN\" data-theme=\"{mode}\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<style id=\"theme-css\">\n{css}</style>\n<style>\n{base}{extra}</style>\n{boot}</head>\n<body>\n",
        title = esc(title),
        mode = esc(mode.trim()),
        css = webkit_prefix_css(&theme_css(deck)),
        base = webkit_prefix_css(BASE_CSS),
        extra = webkit_prefix_css(extra_css),
        boot = boot_script.unwrap_or(""),
    )
}

/// 首屏防闪：在 head 里先把 data-theme 定好（早于首次绘制）
///
/// `mode` 是最终生效的方案 id；`remember` 为 false 时不读 localStorage
/// （IDE 里「正在查看」的方案不能被上次导出/放映记住的选择顶掉）。
fn theme_boot_script(mode: &str, remember: bool) -> String {
    format!(
        "<script>try{{var m=\"{}\",r={};var s=r?localStorage.getItem('hppt-theme'):null;\
document.documentElement.dataset.theme=(s||m);}}catch(e){{}}</script>\n",
        esc(mode.trim()),
        remember,
    )
}

// ───────────────────────────── 预览壳（页内编辑层） ─────────────────────────────

/// 预览面板的编辑层样式：选中框 + 把手 + 错误提示 toast
const EDIT_CSS: &str = r#"
.el{cursor:pointer;}
.sel-overlay{position:absolute;border:1.5px solid #f472b6;box-sizing:border-box;pointer-events:none;}
.sel-overlay .h{position:absolute;width:9px;height:9px;background:#fff;border:1.5px solid #f472b6;
  border-radius:2px;box-sizing:border-box;pointer-events:auto;}
.sel-overlay .h-nw{cursor:nwse-resize}.sel-overlay .h-se{cursor:nwse-resize}
.sel-overlay .h-ne{cursor:nesw-resize}.sel-overlay .h-sw{cursor:nesw-resize}
.sel-overlay .h-n,.sel-overlay .h-s{cursor:ns-resize}
.sel-overlay .h-e,.sel-overlay .h-w{cursor:ew-resize}
.guide-layer{position:absolute;left:0;top:0;right:0;bottom:0;pointer-events:none;z-index:5;}
.guide-layer .g-v{position:absolute;top:0;bottom:0;width:1px;background:#22d3ee;}
.guide-layer .g-h{position:absolute;left:0;right:0;height:1px;background:#22d3ee;}
.guide-layer .g-tag{position:absolute;font:11px/1 ui-monospace,Menlo,monospace;color:#0b1220;
  background:#22d3ee;padding:2px 4px;border-radius:3px;white-space:nowrap;}
.sel-overlay .h-nw{left:-5px;top:-5px}
.sel-overlay .h-n{left:50%;top:-5px;margin-left:-5px}
.sel-overlay .h-ne{right:-5px;top:-5px}
.sel-overlay .h-e{right:-5px;top:50%;margin-top:-5px}
.sel-overlay .h-se{right:-5px;bottom:-5px}
.sel-overlay .h-s{left:50%;bottom:-5px;margin-left:-5px}
.sel-overlay .h-sw{left:-5px;bottom:-5px}
.sel-overlay .h-w{left:-5px;top:50%;margin-top:-5px}
/* 选中框右上角的小圆点：点一下把当前元素加入 AI 上下文 */
.sel-overlay .ctx-add{position:absolute;right:-9px;top:-34px;width:24px;height:24px;
  display:flex;align-items:center;justify-content:center;padding:0;box-sizing:border-box;
  border-radius:50%;border:1px solid #f472b6;background:#fdf2f8;color:#be185d;
  font:10px/1 ui-monospace,Menlo,monospace;letter-spacing:-.2px;cursor:pointer;
  pointer-events:auto;box-shadow:0 1px 3px rgba(0,0,0,.28);}
.sel-overlay .ctx-add:hover{background:#f472b6;color:#fff;}
#toast{position:fixed;left:50%;bottom:20px;transform:translateX(-50%);background:#111827;color:#e5e7eb;
  font:12px/1.6 ui-monospace,Menlo,monospace;padding:8px 14px;border-radius:8px;opacity:0;
  transition:opacity .15s;max-width:84%;white-space:pre-wrap;pointer-events:none;z-index:10;}
#toast.show{opacity:1}
#toast.err{color:#fca5a5;box-shadow:0 0 0 1px #7f1d1d inset}
"#;

/// 页内编辑层：Rust 通过 `window.__ide.*` 驱动。
/// 占位符 `__W__` / `__H__` 由 Rust 替换为画布尺寸。
const IDE_JS: &str = r#"
window.__ide = (function () {
  var W = __W__, H = __H__;
  var host = document.getElementById('stage-host');
  var userCss = document.getElementById('user-css');
  var toastEl = document.getElementById('toast');
  var fitEl = document.getElementById('fit');
  var selected = null;
  var persisted = '';
  var scale = 1;
  var toastTimer = 0;
  var drag = null;

  function post(obj) {
    try { window.ipc.postMessage(JSON.stringify(obj)); } catch (e) {}
  }

  function toast(msg, isErr) {
    toastEl.textContent = msg;
    toastEl.classList.toggle('err', !!isErr);
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toastEl.classList.remove('show'); }, 2600);
  }

  var zoomAbs = null;   // null = 适应窗口；否则为绝对缩放（1.0 = 100%）
  var panX = 0, panY = 0;   // 放大后超出视口的平移量（视口像素）

  // 缩放吸附：1x 屏上把画布放大到非整数倍时，字边会落在分数设备像素上（发虚）。
  // 策略：1x 屏 + 放大适配（k≥1）时向下吸附到 0.5 的步长（1.0 / 1.5 / 2.0…），
  // 保证装得下且留边不多；Retina（dpr>1.25）和缩小适配（k<1）保持原样填满。
  function crispScale(k) {
    var dpr = window.devicePixelRatio || 1;
    if (dpr > 1.25 || k < 1) return k;
    var s = Math.floor(k * 2 + 1e-6) / 2;   // 向下吸附到 0.5 步长
    // 只在「几乎不缩水」时吸附：画面的实际缩放别低于 fit 的 92%，
    // 否则宁可保持铺满窗口（自适应优先，模糊换不来那点边距）
    return s >= 1 && s >= k * 0.92 ? s : k;
  }


  // 放大后能移多远：内容超出视口的部分 / 2（内容比视口小就锁在 0 = 居中）
  function clampPan() {
    var sw = W * scale, sh = H * scale;
    var mx = Math.max(0, (sw - window.innerWidth) / 2);
    var my = Math.max(0, (sh - window.innerHeight) / 2);
    panX = Math.min(mx, Math.max(-mx, panX));
    panY = Math.min(my, Math.max(-my, panY));
  }

  function fit() {
    var fitK = Math.min(window.innerWidth / W, window.innerHeight / H);
    scale = crispScale(zoomAbs == null ? fitK : zoomAbs);
    clampPan();
    // 居中偏移取整到设备像素：分数偏移会让合成的图层被双线性重采样 → 文字发虚
    var dpr = window.devicePixelRatio || 1;
    var tx = Math.round(((window.innerWidth - W * scale) / 2 + panX) * dpr) / dpr;
    var ty = Math.round(((window.innerHeight - H * scale) / 2 + panY) * dpr) / dpr;
    fitEl.style.transform = 'translate(' + tx + 'px,' + ty + 'px) scale(' + scale + ')';
  }

  // 换画布尺寸（16:9 ↔ 4:3）：改 CSS 变量 --w/--h 并重新适配
  function setCanvas(w, h) {
    W = w; H = h;
    document.documentElement.style.setProperty('--w', w + 'px');
    document.documentElement.style.setProperty('--h', h + 'px');
    panX = 0; panY = 0;
    fit();
  }

  // 0 / null → 适应窗口；>0 → 绝对缩放（1 = 100%）
  function setZoom(z) {
    zoomAbs = (z && z > 0) ? z : null;
    panX = 0; panY = 0;   // 换缩放先回居中
    fit();
  }

  // 把某个元素挪进视野（选中/放大后它可能在外面）
  // 能放下就把整块挪进来；放不下（比视口还大）就把它居中。
  function ensureVisible(el) {
    if (!el) return;
    if (!stage()) return;
    var vw = window.innerWidth, vh = window.innerHeight;
    var sw = W * scale, sh = H * scale;
    if (sw <= vw && sh <= vh) return;      // 整幅画面都在视口内，不用挪
    var pad = 40;
    var ew = el.offsetWidth * scale, eh = el.offsetHeight * scale;
    // 元素中心在视口里的坐标 = 视口中心 + 平移 + 缩放后的偏移
    var cx = vw / 2 + panX + (el.offsetLeft + el.offsetWidth / 2 - W / 2) * scale;
    var cy = vh / 2 + panY + (el.offsetTop + el.offsetHeight / 2 - H / 2) * scale;
    if (ew + pad * 2 <= vw) {
      if (cx + ew / 2 > vw - pad) panX -= (cx + ew / 2) - (vw - pad);
      if (cx - ew / 2 < pad) panX += pad - (cx - ew / 2);
    } else {
      panX -= cx;
    }
    if (eh + pad * 2 <= vh) {
      if (cy + eh / 2 > vh - pad) panY -= (cy + eh / 2) - (vh - pad);
      if (cy - eh / 2 < pad) panY += pad - (cy - eh / 2);
    } else {
      panY -= cy;
    }
    fit();
  }

  // 滚轮平移（放大后才有效；夹取会把它锁回居中）
  window.addEventListener('wheel', function (e) {
    if (e.ctrlKey || e.metaKey) return;
    panX -= e.deltaX;
    panY -= e.deltaY;
    fit();
    e.preventDefault();
  }, { passive: false });

  function stage() { return host.querySelector('.stage'); }
  function elById(id) {
    var st = stage();
    return st ? st.querySelector('[data-id="' + id + '"]') : null;
  }

  // 全量同步：html 来自 Rust 的 renderer，js 是工程里持久化的脚本
  // runJs=false 时不重跑持久化脚本（拖拽回写帧时用，避免「脚本改模型 → apply → 再跑脚本」自激循环）
  function apply(html, js, runJs, css) {
    if (typeof js === 'string') persisted = js;
    // css 传了就静默刷新 `#user-css`（不弹 toast）：AI 改稿 / 回填输入框时用
    if (typeof css === 'string' && userCss) userCss.textContent = css;
    host.innerHTML = html;
    drawSelection();
    fit();
    if (runJs !== false) runPersisted();
  }

  function runPersisted() {
    if (!persisted || !persisted.trim()) return;
    try {
      new Function(persisted).call(window);
    } catch (e) {
      toast('工程脚本出错：' + (e && e.message ? e.message : e), true);
    }
  }

  function drawSelection() {
    var st = stage();
    if (!st) return;
    var old = st.querySelector('.sel-overlay');
    if (old) old.remove();
    if (!selected) return;
    var el = elById(selected);
    if (!el) return;
    var box = document.createElement('div');
    box.className = 'sel-overlay';
    box.style.left = el.offsetLeft + 'px';
    box.style.top = el.offsetTop + 'px';
    box.style.width = el.offsetWidth + 'px';
    box.style.height = el.offsetHeight + 'px';
    ['nw','n','ne','e','se','s','sw','w'].forEach(function (p) {
      var h = document.createElement('i');
      h.className = 'h h-' + p;
      h.setAttribute('data-dir', p);
      box.appendChild(h);
    });
    // 右上角小圆点：加入 AI 上下文（挡住 mousedown，否则会被当成“点空白”取消选中）
    var ctxBtn = document.createElement('button');
    ctxBtn.className = 'ctx-add';
    ctxBtn.type = 'button';
    ctxBtn.title = '加入 AI 上下文';
    ctxBtn.textContent = 'AI';
    ctxBtn.addEventListener('mousedown', function (e) {
      e.preventDefault();
      e.stopPropagation();
    });
    ctxBtn.addEventListener('click', function (e) {
      e.preventDefault();
      e.stopPropagation();
      post({ type: 'ctx-add', id: selected });
      toast('已加入 AI 上下文：' + selected);
    });
    box.appendChild(ctxBtn);
    st.appendChild(box);
  }

  function select(id, silent) {
    selected = id;
    drawSelection();
    ensureVisible(elById(id));
    if (!silent) post({ type: 'select', id: id });
  }
  function clearSelection() {
    if (selected === null) return;
    selected = null;
    drawSelection();
    post({ type: 'select', id: null });
  }

  function setCss(css) {
    userCss.textContent = css;
    toast(css.trim() ? '已应用 CSS（' + css.length + ' 字符）' : '已清空 CSS');
  }

  function runScript(code) {
    try {
      var r = new Function(code).call(window);
      toast('脚本已运行' + (r === undefined ? '' : '，返回 ' + String(r).slice(0, 80)));
      return true;
    } catch (e) {
      toast('脚本出错：' + (e && e.message ? e.message : e), true);
      return false;
    }
  }

  function info() {
    var st = stage();
    if (!st) return { slide: null, elements: [] };
    return {
      slide: st.getAttribute('data-slide-id'),
      selected: selected,
      elements: [].slice.call(st.querySelectorAll('.el')).map(function (el) {
        return {
          id: el.getAttribute('data-id'),
          type: el.getAttribute('data-type'),
          x: el.offsetLeft, y: el.offsetTop,
          w: el.offsetWidth, h: el.offsetHeight,
          // 图片元素没有 textContent，用 alt 当描述（调试 / 读回都用得上）
          text: (el.textContent || (function () {
            var im = el.querySelector && el.querySelector('img');
            return im ? (im.getAttribute('alt') || '') : '';
          })() || '').slice(0, 24),
        };
      }),
    };
  }

  // ── 吸附参考线 ──
  var SNAP_PX = 8;          // 屏幕像素阈值，换算成画布单位用 * / scale
  var SNAP_LABEL = true;    // 参考线旁标注吸附到谁

  // 吸附目标：画布左/中/右、上/中/下 + 其它元素的左中右、上中下
  function snapTargets(exceptId) {
    var st = stage();
    var xs = [{ v: 0, tag: '画布左' }, { v: W / 2, tag: '画布中' }, { v: W, tag: '画布右' }];
    var ys = [{ v: 0, tag: '画布上' }, { v: H / 2, tag: '画布中' }, { v: H, tag: '画布下' }];
    if (!st) return { xs: xs, ys: ys };
    [].slice.call(st.querySelectorAll('.el')).forEach(function (el) {
      var id = el.getAttribute('data-id');
      if (id === exceptId) return;
      var l = el.offsetLeft, t = el.offsetTop, w = el.offsetWidth, h = el.offsetHeight;
      xs.push({ v: l, tag: id + ' 左' }, { v: l + w / 2, tag: id + ' 中' }, { v: l + w, tag: id + ' 右' });
      ys.push({ v: t, tag: id + ' 上' }, { v: t + h / 2, tag: id + ' 中' }, { v: t + h, tag: id + ' 下' });
    });
    return { xs: xs, ys: ys };
  }

  // 在候选边里找最近的吸附点；返回 { d: 需要补的位移, at: 吸附线位置, tag }
  function bestSnap(candidates, targets, thresh) {
    var best = null;
    for (var i = 0; i < candidates.length; i++) {
      for (var j = 0; j < targets.length; j++) {
        var d = targets[j].v - candidates[i];
        if (Math.abs(d) <= thresh && (!best || Math.abs(d) < Math.abs(best.d))) {
          best = { d: d, at: targets[j].v, tag: targets[j].tag };
        }
      }
    }
    return best;
  }

  function clearGuides() {
    var st = stage();
    if (!st) return;
    var layer = st.querySelector('.guide-layer');
    if (layer) layer.innerHTML = '';
  }

  function drawGuides(gx, gy) {
    var st = stage();
    if (!st) return;
    var layer = st.querySelector('.guide-layer');
    if (!layer) {
      layer = document.createElement('div');
      layer.className = 'guide-layer';
      st.appendChild(layer);
    }
    layer.innerHTML = '';
    if (gx) {
      var v = document.createElement('i');
      v.className = 'g-v';
      v.style.left = gx.at + 'px';
      layer.appendChild(v);
      if (SNAP_LABEL) {
        var t = document.createElement('span');
        t.className = 'g-tag';
        t.style.left = (gx.at + 4) + 'px';
        t.style.top = '6px';
        t.textContent = gx.tag;
        layer.appendChild(t);
      }
    }
    if (gy) {
      var h = document.createElement('i');
      h.className = 'g-h';
      h.style.top = gy.at + 'px';
      layer.appendChild(h);
      if (SNAP_LABEL) {
        var t2 = document.createElement('span');
        t2.className = 'g-tag';
        t2.style.left = '6px';
        t2.style.top = (gy.at + 4) + 'px';
        t2.textContent = gy.tag;
        layer.appendChild(t2);
      }
    }
  }

  // ── 拖拽 / 缩放（坐标换算除以画布缩放） ──
  function beginDrag(e, mode, dir) {
    var el = elById(selected);
    if (!el) return;
    var targets = snapTargets(selected);
    drag = {
      mode: mode, dir: dir || '',
      sx: e.clientX, sy: e.clientY,
      x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight,
      el: el, cur: null,
      // 图片元素记下来：角柄缩放**默认等比**（按住 Shift 放开）；普通元素相反
      isImg: el.getAttribute('data-type') === 'image',
      tx: targets.xs, ty: targets.ys,
      thresh: SNAP_PX / scale,
    };
    e.preventDefault();
  }

  function onMove(e) {
    if (!drag) return;
    var dx = (e.clientX - drag.sx) / scale;
    var dy = (e.clientY - drag.sy) / scale;
    var x = drag.x, y = drag.y, w = drag.w, h = drag.h;
    var gx = null, gy = null;

    if (drag.mode === 'move') {
      x += dx; y += dy;
      var bx = bestSnap([x, x + w / 2, x + w], drag.tx, drag.thresh);
      if (bx) { x += bx.d; gx = bx; }
      var by = bestSnap([y, y + h / 2, y + h], drag.ty, drag.thresh);
      if (by) { y += by.d; gy = by; }
    } else {
      var d = drag.dir;
      if (d.indexOf('w') >= 0) {
        x += dx; w -= dx;
        var bw = bestSnap([x], drag.tx, drag.thresh);
        if (bw) { x += bw.d; w -= bw.d; gx = bw; }
      }
      if (d.indexOf('e') >= 0) {
        w += dx;
        var be = bestSnap([x + w], drag.tx, drag.thresh);
        if (be) { w += be.d; gx = be; }
      }
      if (d.indexOf('n') >= 0) {
        y += dy; h -= dy;
        var bn = bestSnap([y], drag.ty, drag.thresh);
        if (bn) { y += bn.d; h -= bn.d; gy = bn; }
      }
      if (d.indexOf('s') >= 0) {
        h += dy;
        var bs = bestSnap([y + h], drag.ty, drag.thresh);
        if (bs) { h += bs.d; gy = bs; }
      }

      // ── 等比缩放（Q2）──
      // 角柄：图片默认等比（Shift 放开）；普通元素反之（Shift 等比）
      // 边柄：自由；Shift 等比（以对边为锚点、另一轴居中）
      var corner = d.length === 2;
      var wantAspect = corner
        ? (drag.isImg ? !e.shiftKey : e.shiftKey)
        : e.shiftKey;
      if (wantAspect && drag.w > 0 && drag.h > 0) {
        var ratio = drag.w / drag.h;
        // 哪根轴推动（位移大的那边主导）
        var horiz = d.indexOf('w') >= 0 || d.indexOf('e') >= 0;
        var vert = d.indexOf('n') >= 0 || d.indexOf('s') >= 0;
        var wDrives = horiz && (!vert || Math.abs(dx) >= Math.abs(dy));
        if (wDrives) {
          h = w / ratio;
        } else {
          w = h * ratio;
        }
        // 锚点：对角（角柄）或对边 + 另一轴居中（边柄）
        var ax, ay, anchorX = 0, anchorY = 0;
        if (d.indexOf('w') >= 0) { ax = drag.x + drag.w; anchorX = 1; }
        else if (d.indexOf('e') >= 0) { ax = drag.x; anchorX = 0; }
        else { anchorX = 2; }   // 没水平边：水平方向保持中心
        if (d.indexOf('n') >= 0) { ay = drag.y + drag.h; anchorY = 1; }
        else if (d.indexOf('s') >= 0) { ay = drag.y; anchorY = 0; }
        else { anchorY = 2; }
        x = anchorX === 2 ? drag.x + drag.w / 2 - w / 2 : (anchorX === 1 ? ax - w : ax);
        y = anchorY === 2 ? drag.y + drag.h / 2 - h / 2 : (anchorY === 1 ? ay - h : ay);
        gx = null; gy = null;   // 比例锁定时不再显示吸附参考线（避免和等比数学打架）
      }
    }

    if (w < 8) { w = 8; }
    if (h < 8) { h = 8; }
    x = Math.round(x); y = Math.round(y); w = Math.round(w); h = Math.round(h);
    drag.cur = { x: x, y: y, w: w, h: h };
    var s = drag.el.style;
    s.left = x + 'px'; s.top = y + 'px'; s.width = w + 'px'; s.height = h + 'px';
    drawSelection();
    drawGuides(gx, gy);
  }

  function onUp() {
    if (!drag) return;
    var cur = drag.cur, el = drag.el;
    drag = null;
    clearGuides();
    if (!cur) return;
    // 抹掉拖拽期间写的 inline 样式，由 Rust 写模型后再 apply 统一重建
    el.style.left = ''; el.style.top = ''; el.style.width = ''; el.style.height = '';
    post({ type: 'frame', id: selected, x: cur.x, y: cur.y, w: cur.w, h: cur.h });
    drawSelection();
  }

  // Delete / Backspace 删除选中的元素（只在页面里选中了元素时；输入框在 GPUI 那边，不冲突）
  window.addEventListener('keydown', function (e) {
    if (!selected) return;
    var k = e.key;
    if ((k === 'Delete' || k === 'Backspace') && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      post({ type: 'delete', id: selected });
      selected = null;
      drawSelection();
    }
  });

  var panDrag = null;

  host.addEventListener('mousedown', function (e) {
    // 中键拖动 = 平移（deck 里若有全画布背景形状，就没有“空白处”可拖）
    if (e.button === 1 && zoomAbs != null) {
      panDrag = { sx: e.clientX, sy: e.clientY, px: panX, py: panY };
      e.preventDefault();
      return;
    }
    var handle = e.target && e.target.closest ? e.target.closest('.sel-overlay .h') : null;
    if (handle && selected) { beginDrag(e, 'resize', handle.getAttribute('data-dir')); return; }
    var el = e.target && e.target.closest ? e.target.closest('.el') : null;
    if (el && host.contains(el)) {
      var id = el.getAttribute('data-id');
      if (selected !== id) select(id);
      beginDrag(e, 'move', '');
    } else {
      clearSelection();
      // 放大后：空白处按住拖动 = 平移画面
      if (zoomAbs != null) { panDrag = { sx: e.clientX, sy: e.clientY, px: panX, py: panY }; e.preventDefault(); }
    }
  });

  window.addEventListener('mousemove', function (e) {
    if (!panDrag) return;
    panX = panDrag.px + (e.clientX - panDrag.sx);
    panY = panDrag.py + (e.clientY - panDrag.sy);
    fit();
  });
  window.addEventListener('mouseup', function () { panDrag = null; });
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
  window.addEventListener('resize', fit);

  fit();
  post({ type: 'ready' });

  return {
    apply: apply,
    // 方案切换：只改 <html data-theme>（CSS 全部现成，不重排）
    setScheme: function (id) { document.documentElement.dataset.theme = id; },
    // 方案的颜色/字体改了以后，替换 head 里的 theme-css（预览壳不重载）
    setThemeCss: function (css) {
      var el = document.getElementById('theme-css');
      if (el) el.textContent = css;
    },
    select: select,
    clearSelection: clearSelection,
    setZoom: setZoom,
    setCanvas: setCanvas,
    setCss: setCss,
    runScript: runScript,
    info: info,
    toast: toast,
  };
})();
"#;

/// 预览壳：只加载一次；之后 Rust 用 `window.__ide.apply(...)` 增量更新
#[allow(dead_code)]
pub fn preview_shell(deck: &Deck, index: usize) -> String {
    let mode = deck.default_scheme();
    preview_shell_with_scheme(deck, index, &mode)
}

/// 指定「正在查看」的方案渲染预览壳（`mode` 通常来自 IDE 的 `preview_scheme`）
pub fn preview_shell_with_scheme(deck: &Deck, index: usize, mode: &str) -> String {
    let mut s = head(deck, "预览", PREVIEW_CSS, None, mode);
    // 编辑态：`html.editing` 让动效暂停（motion_css 里的闸门④）；放映/导出没有这个类，动效照常
    s = s.replacen("<html lang=\"zh-CN\"", "<html class=\"editing\" lang=\"zh-CN\"", 1);
    s.push_str(&format!("<style>{}</style>\n", webkit_prefix_css(EDIT_CSS)));
    s.push_str("<div id=\"fit\"><div id=\"stage-host\">\n");
    if let Some(slide) = deck.slides.get(index) {
        s.push_str(&slide_html(deck, slide));
    }
    // 编辑模式**不放放映 chrome**（进度条/圆点/目录…）：那是放映态的东西，
    // 想看得见就去「预览」模式（等价于打开导出 HTML）。
    s.push_str("</div></div>\n<div id=\"toast\"></div>\n<style id=\"user-css\">");
    s.push_str(&safe_css(&webkit_prefix_css(&deck.css)));
    s.push_str("</style>\n<script>\n");
    s.push_str(
        &IDE_JS
            .replace("__W__", &n(deck.meta.w))
            .replace("__H__", &n(deck.meta.h)),
    );
    s.push_str("</script>\n</body>\n</html>\n");
    s
}

// ───────────────────────────── 导出壳 JS（翻页 + chrome + 快捷键） ─────────────────────────────

const EXPORT_JS: &str = r#"(function(){
  var W=__W__, H=__H__;
  var CFG=__CFG__;
  var AP=__AP__;
  var SCHEMES=__SCHEMES__;        // 可用方案 id 列表（首项 = 默认 dark）
  var HAS_THEME=SCHEMES.length>1;
  window.__schemes=SCHEMES;       // 供调试/测试读（不影响行为）
  var slides=[].slice.call(document.querySelectorAll('.slide'));
  // 缩放吸附：与编辑壳同一套策略（1x 屏放大时向下吸附到 0.5 步长；Retina / 缩小不变）
  function crispScale(k){
    var dpr=window.devicePixelRatio||1;
    if(dpr>1.25 || k<1) return k;
    var s=Math.floor(k*2+1e-6)/2;
    return s>=1 && s>=k*0.92 ? s : k;   // 缩水超过 8% 就不吸附，保持铺满
  }
  var pg=document.getElementById('pg');
  var bar=document.querySelector('#progress i');
  var dotsBox=document.querySelector('.dots');
  var prevBtn=document.querySelector('[data-nav="prev"]');
  var nextBtn=document.querySelector('[data-nav="next"]');
  var playBtn=document.querySelector('[data-nav="play"]');
  var outlineBtn=document.getElementById('outline-btn');
  var outline=document.getElementById('outline');
  var outlineList=outline?outline.querySelector('ol'):null;
  var themeBtn=document.getElementById('theme-btn');
  var i=0;

  function fit(){
    var dpr=window.devicePixelRatio||1;
    var k=crispScale(Math.min(window.innerWidth/W, window.innerHeight/H));
    // 居中偏移取整到设备像素，避开双线性重采样造成的发虚
    var tx=Math.round((window.innerWidth-W*k)/2*dpr)/dpr;
    var ty=Math.round((window.innerHeight-H*k)/2*dpr)/dpr;
    slides.forEach(function(s){
      s.style.setProperty('--k', k);
      s.style.setProperty('--tx', tx+'px');
      s.style.setProperty('--ty', ty+'px');
    });
  }

  function buildDots(){
    if(!dotsBox) return;
    slides.forEach(function(s,k){
      var d=document.createElement('i');
      d.title=s.getAttribute('data-title')||'';
      d.addEventListener('click',function(e){ e.stopPropagation(); if(apRunning) apStop(); show(k); });
      dotsBox.appendChild(d);
    });
  }

  // 目录只列「章节页」（data-type="section"）；一页章节都没有时退回列全部页，保证目录仍可用
  var outlineIdx=[];
  function buildOutline(){
    if(!outlineList) return;
    var secs=[];
    slides.forEach(function(s,k){ if((s.getAttribute('data-type')||'').trim()==='section') secs.push(k); });
    outlineIdx = secs.length ? secs : slides.map(function(_s,k){ return k; });
    var bySection = outlineIdx.length !== slides.length;
    outlineIdx.forEach(function(k,ord){
      var s=slides[k];
      var li=document.createElement('li');
      li.setAttribute('data-i',String(k));
      var b=document.createElement('b');
      // 编号 = 章节顺序号（01 / 02 …），不是页码；退回列全部页时才用页码
      b.textContent = bySection ? (ord<9?'0':'')+(ord+1) : String(k+1);
      li.appendChild(b);
      li.appendChild(document.createTextNode(s.getAttribute('data-title')||s.getAttribute('data-slide-id')||''));
      li.addEventListener('click',function(){ if(apRunning) apStop(); show(k); closeOutline(); });
      outlineList.appendChild(li);
    });
  }

  function openOutline(){
    if(!outline) return;
    outline.classList.add('open');
    // 打开时把当前页滚进视野（条目多的时候不用手动找）
    var on=outline.querySelector('li.on');
    if(on && on.scrollIntoView) on.scrollIntoView({block:'center'});
  }
  function closeOutline(){ if(outline) outline.classList.remove('open'); }

  // ── 步骤引擎（reveal：逐个出现；focus：全部在场再轮流高亮） ──
  var stepPos=0;

  function modeOf(slide){ return (slide.getAttribute('data-step-mode')||'').trim(); }
  function spotlightOn(slide){ return slide.getAttribute('data-spotlight')==='1'; }

  function stepGroups(slide){
    var els=[].slice.call(slide.querySelectorAll('[data-step]'));
    var map={};
    els.forEach(function(e){
      var n=parseInt(e.getAttribute('data-step'),10)||0;
      (map[n]=map[n]||[]).push(e);
    });
    var keys=Object.keys(map).map(Number).sort(function(a,b){return a-b});
    var cfg=apCfgOf(slide);
    var order=(cfg&&cfg.order&&cfg.order.length)?cfg.order:null;
    if(order){
      var out=[];
      order.forEach(function(n){ if(map[n]) out.push(map[n]); });
      keys.forEach(function(n){ if(order.indexOf(n)<0) out.push(map[n]); });
      return out;
    }
    return keys.map(function(n){return map[n];});
  }

  // focus 模式的高亮候选：优先带 data-focusable 的组，没有就退回全部
  function focusGroups(slide){
    var g=stepGroups(slide);
    var f=g.filter(function(grp){
      return grp.some(function(e){ return e.getAttribute('data-focusable')==='1'; });
    });
    return f.length?f:g;
  }

  function resetSteps(){
    slides.forEach(function(s){
      s.classList.remove('steps-mode','spotlight');
      [].slice.call(s.querySelectorAll('[data-step]')).forEach(function(e){
        e.classList.remove('shown','step-current','active');
      });
    });
    stepPos=0;
  }

  function enterSteps(slide){
    var mode=modeOf(slide);
    if(!mode||mode==='none') return;
    slide.classList.add('steps-mode');
    if(mode==='focus'){
      // 全部在场，等着轮流高亮
      [].slice.call(slide.querySelectorAll('[data-step]')).forEach(function(e){ e.classList.add('shown'); });
    }
  }

  function revealNext(slide){
    var g=stepGroups(slide);
    if(stepPos>=g.length) return false;
    [].slice.call(slide.querySelectorAll('.step-current')).forEach(function(e){ e.classList.remove('step-current'); });
    g[stepPos].forEach(function(e){ e.classList.add('shown'); });
    if(g[stepPos][0]) g[stepPos][0].classList.add('step-current');
    if(spotlightOn(slide)) slide.classList.add('spotlight');
    stepPos++;
    return true;
  }

  function focusNext(slide){
    var g=focusGroups(slide);
    if(stepPos>=g.length) return false;
    [].slice.call(slide.querySelectorAll('[data-step].active')).forEach(function(e){ e.classList.remove('active'); });
    g[stepPos].forEach(function(e){ e.classList.add('active'); });
    slide.classList.add('spotlight');
    stepPos++;
    return true;
  }

  function stepBack(slide){
    var mode=modeOf(slide);
    if(!mode||stepPos<=0) return false;
    var g=(mode==='focus')?focusGroups(slide):stepGroups(slide);
    stepPos--;
    if(mode==='focus'){
      [].slice.call(slide.querySelectorAll('[data-step].active')).forEach(function(e){ e.classList.remove('active'); });
      if(stepPos>0){ g[stepPos-1].forEach(function(e){ e.classList.add('active'); }); }
      else { slide.classList.remove('spotlight'); }
    } else {
      g[stepPos].forEach(function(e){ e.classList.remove('shown','step-current'); });
      [].slice.call(slide.querySelectorAll('.step-current')).forEach(function(e){ e.classList.remove('step-current'); });
      if(stepPos>0){
        [].slice.call(slide.querySelectorAll('.step-current')).forEach(function(e){ e.classList.remove('step-current'); });
        if(g[stepPos-1][0]) g[stepPos-1][0].classList.add('step-current');
      } else if(!spotlightOn(slide)){
        slide.classList.remove('spotlight');
      } else {
        slide.classList.remove('spotlight');
      }
    }
    return true;
  }

  // 前进：先把当前页的步骤走完，再翻页
  function next(){
    if(apRunning) apStop();
    var s=slides[i];
    if(s){
      var mode=modeOf(s);
      if(mode==='reveal' && revealNext(s)) return;
      if(mode==='focus' && focusNext(s)) return;
    }
    show(i+1, 1);
  }

  // 后退：先把当前页的步骤退回去，再翻页
  function prev(){
    if(apRunning) apStop();
    var s=slides[i];
    if(s && stepBack(s)) return;
    show(i-1, -1);
  }

  function show(n, dir){
    var target=Math.max(0,Math.min(slides.length-1,n));
    var forward=(dir===undefined)?(target>=i):(dir>=0);
    resetSteps();
    i=target;
    slides.forEach(function(s,k){
      s.classList.toggle('active',k===i);
      s.classList.toggle('from-top', k===i && !forward);
    });
    enterSteps(slides[i]);
    if(pg) pg.textContent=(slides.length?i+1:0)+' / '+slides.length;
    if(bar) bar.style.width=((i+1)/Math.max(1,slides.length)*100)+'%';
    if(dotsBox){
      Array.prototype.forEach.call(dotsBox.children,function(d,k){
        d.classList.toggle('on',k===i);
        d.classList.toggle('done',k<i);
      });
    }
    if(outlineList){
      // 目录只列章节：高亮「当前页所在的章节」（退回列全部页时就是精确匹配）
      var cur=-1;
      for(var q=0;q<outlineIdx.length;q++){ if(outlineIdx[q]<=i) cur=outlineIdx[q]; }
      Array.prototype.forEach.call(outlineList.children,function(li){
        li.classList.toggle('on',parseInt(li.getAttribute('data-i'),10)===cur);
      });
    }
    if(prevBtn) prevBtn.disabled=(i===0);
    if(nextBtn) nextBtn.disabled=(i===slides.length-1);
    if(location.hash!=='#'+(i+1)) history.replaceState(null,'','#'+(i+1));
  }

  // ── 自动播放 ──
  var apRunning=false, apToken=0, apTimer=null;

  function slideId(slide){ return slide.getAttribute('data-slide-id')||''; }
  function apCfgOf(slide){ return (AP.slides&&AP.slides[slideId(slide)])||{}; }
  function apStop(){
    apRunning=false; apToken++;
    if(apTimer){ clearTimeout(apTimer); apTimer=null; }
    if(playBtn){ playBtn.textContent='▶'; playBtn.classList.remove('playing'); playBtn.setAttribute('aria-label','自动播放'); }
  }
  function apStart(){
    if(!AP.enabled) return;
    apRunning=true; apToken++;
    if(playBtn){ playBtn.textContent='⏸'; playBtn.classList.add('playing'); playBtn.setAttribute('aria-label','暂停播放'); }
    apTick();
  }
  function apLater(ms, token, fn){
    apTimer=setTimeout(function(){ if(token===apToken && apRunning) fn(); }, ms);
  }
  function apTick(){
    var token=apToken;
    var s=slides[i];
    if(!s){ apStop(); return; }
    var mode=modeOf(s);
    var cfg=apCfgOf(s);
    var durs=cfg.durations||[];
    var dflt=(AP.defaultDuration||2)*1000;
    var dur=function(k){ var v=durs[k]; return (v==null?dflt:v*1000); };

    if(mode==='reveal' || mode==='focus'){
      var g=(mode==='focus')?focusGroups(s):stepGroups(s);
      if(stepPos < g.length){
        var ok=(mode==='reveal')?revealNext(s):focusNext(s);
        if(ok){ apLater(dur(stepPos-1), token, apTick); return; }
      }
    }
    // 步骤走完：停顿 slideDelay 再翻页
    apLater((AP.slideDelay||0)*1000, token, function(){
      if(i+1 < slides.length){ show(i+1, 1); apTick(); }
      else { apStop(); }
    });
  }
  function apToggle(){ apRunning ? apStop() : apStart(); }

  function themeGlyph(t){ return t==='dark'?'☀':(t==='light'?'☾':'◑'); }
  function setTheme(t){
    document.documentElement.dataset.theme=t;
    if(themeBtn){ themeBtn.textContent=themeGlyph(t); themeBtn.title='方案：'+t; }
    if(CFG.remember){ try{ localStorage.setItem('hppt-theme',t); }catch(e){} }
  }
  // T 键 / 按钮：在全部方案之间循环（dark → light → jbf-blue → jbf-dark → …）
  function toggleTheme(){
    if(!HAS_THEME) return;
    var cur=document.documentElement.dataset.theme||'dark';
    var k=SCHEMES.indexOf(cur);
    setTheme(SCHEMES[(k+1)%SCHEMES.length]);
  }

  window.addEventListener('resize',fit);

  window.addEventListener('keydown',function(e){
    if(e.metaKey||e.ctrlKey||e.altKey) return;
    var k=e.key;
    if(k==='ArrowRight'||k===' '||k==='PageDown'||k==='ArrowDown'||k==='Enter'){ next(); e.preventDefault(); }
    else if(k==='ArrowLeft'||k==='PageUp'||k==='ArrowUp'||k==='Backspace'){ prev(); e.preventDefault(); }
    else if(k==='Home'){ show(0); }
    else if(k==='End'){ show(slides.length-1); }
    else if(k==='Escape'){
      // 目录开着先关目录；否则在 IDE 的「预览」里退出预览（独立打开导出件时无 window.ipc，不生效）
      if(outline&&outline.classList.contains('open')) closeOutline();
      else if(window.ipc){ try{ window.ipc.postMessage(JSON.stringify({type:'exit-preview'})); }catch(err){} }
    }
    else if(k==='o'||k==='O'){ outline&&outline.classList.contains('open')?closeOutline():openOutline(); }
    else if(k==='t'||k==='T'){ toggleTheme(); }
    else if(k==='p'||k==='P'){ apToggle(); e.preventDefault(); }
    else if(k==='f'||k==='F'){
      if(document.fullscreenElement) document.exitFullscreen();
      else if(document.documentElement.requestFullscreen) document.documentElement.requestFullscreen();
    }
  });

  // ── S5：折叠 / 点击聚焦 / 跳页 ──
  function toggleFold(tr){
    var open=tr.getAttribute('data-fold-open')==='1';
    var nextState=!open;
    tr.setAttribute('data-fold-open',nextState?'1':'0');
    tr.classList.toggle('fold-open',nextState);
    (tr.getAttribute('data-fold')||'').split(',').map(function(x){return x.trim()}).filter(Boolean).forEach(function(id){
      var t=document.querySelector('.slide [data-id="'+id+'"]');
      if(t){ t.classList.toggle('fold-hidden',!nextState); }
    });
    if(tr.getAttribute('data-type')==='text'){
      var lab=nextState?tr.getAttribute('data-less'):tr.getAttribute('data-more');
      if(lab) tr.textContent=lab;
    }
  }

  function refreshSpotlight(slide){
    var any=slide.querySelectorAll('[data-action="focus"].active, [data-step].active').length>0;
    if(any && slide.getAttribute('data-spotlight')==='1') slide.classList.add('spotlight');
    else if(!slide.querySelectorAll('[data-step].active').length) slide.classList.remove('spotlight');
  }

  function toggleFocusAct(el){
    var slide=slides[i];
    var was=el.classList.contains('active');
    [].slice.call(slide.querySelectorAll('[data-action="focus"].active')).forEach(function(x){x.classList.remove('active');});
    if(!was){
      var g=el.getAttribute('data-group');
      var members = g ? [].slice.call(slide.querySelectorAll('[data-group="'+g+'"]')) : [el];
      members.forEach(function(x){ x.classList.add('active'); });
    }
    refreshSpotlight(slide);
  }

  function jumpToSlideId(id){
    var k=-1;
    for(var n=0;n<slides.length;n++){ if(slides[n].getAttribute('data-slide-id')===id){ k=n; break; } }
    if(k>=0){ if(apRunning) apStop(); show(k); }
  }

  window.addEventListener('click',function(e){
    var t=e.target;
    if(t && t.closest){
      var fold=t.closest('[data-fold]');
      if(fold){ e.stopPropagation(); toggleFold(fold); return; }
      var act=t.closest('[data-action]');
      if(act){
        var kind=act.getAttribute('data-action');
        if(kind==='focus'){ toggleFocusAct(act); return; }
        if(kind==='goto'){ jumpToSlideId(act.getAttribute('data-goto')); return; }
        if(kind==='toggle'){
          var tgt=document.querySelector('.slide [data-id="'+act.getAttribute('data-target')+'"]');
          if(tgt) tgt.classList.toggle('fold-hidden');
          return;
        }
      }
      if(t.closest('.nav,#pg,.chrome-btn,#outline,.dots')) return;
    }
    if(outline&&outline.classList.contains('open')){ closeOutline(); return; }
    // 左 32% 回退，其余前进（与参考实现一致）
    if(e.clientX < window.innerWidth*0.32) prev(); else next();
  });

  // ── #11 触摸滑动翻页 ──
  var tx=0, ty=0;
  window.addEventListener('touchstart',function(e){
    if(e.touches.length!==1) return;
    tx=e.touches[0].clientX; ty=e.touches[0].clientY;
  },{passive:true});
  window.addEventListener('touchend',function(e){
    if(e.changedTouches.length!==1) return;
    var dx=e.changedTouches[0].clientX-tx;
    var dy=e.changedTouches[0].clientY-ty;
    if(Math.abs(dx)<56 || Math.abs(dx)<Math.abs(dy)) return;
    if(dx<0) next(); else prev();
  },{passive:true});

  if(prevBtn) prevBtn.addEventListener('click',function(e){ e.stopPropagation(); prev(); });
  if(nextBtn) nextBtn.addEventListener('click',function(e){ e.stopPropagation(); next(); });
  if(outlineBtn) outlineBtn.addEventListener('click',function(e){
    e.stopPropagation();
    outline&&outline.classList.contains('open')?closeOutline():openOutline();
  });
  if(outline) outline.addEventListener('click',function(e){
    if(e.target===outline) closeOutline();
  });
  if(themeBtn) themeBtn.addEventListener('click',function(e){ e.stopPropagation(); toggleTheme(); });
  if(playBtn) playBtn.addEventListener('click',function(e){ e.stopPropagation(); apToggle(); });

  // 主题：data-theme 已由 head 里的防闪脚本定好，这里只同步按钮外观
  if(themeBtn && HAS_THEME){
    var curTheme=document.documentElement.dataset.theme||'dark';
    themeBtn.textContent=themeGlyph(curTheme);
    themeBtn.title='方案：'+curTheme;
  }

  buildDots();
  buildOutline();
  // 提示条：出现 0.5s 后显示，5.2s 后淡出（与参考一致）
  var hintEl=document.querySelector('.hint');
  if(hintEl){
    setTimeout(function(){ hintEl.classList.add('show'); }, 500);
    setTimeout(function(){ hintEl.classList.remove('show'); }, 5200);
  }
  var start=parseInt((location.hash||'#1').slice(1),10);
  show(isNaN(start)?0:start-1);
  fit();
  // 与参考实现一致：autoStart 延迟 0.8s 再开始，避免打开就跳页
  if(AP.enabled && AP.autoStart){
    setTimeout(function(){ if(!apRunning) apStart(); }, (AP.autoStartDelay!=null?AP.autoStartDelay:0.8)*1000);
  }
})();"#;

/// 翻页过渡 CSS：`.slide` 用 opacity/visibility + transform 进出场
/// 注意：缩放走 `--k` 变量（JS 只设 `--k`，不再直接写 transform），这样 `translate` 才能叠上去
fn transition_css(deck: &Deck) -> String {
    let t = &deck.transition;
    let dist = n(t.distance);
    let (ex, ey, ex_top, ey_top) = match t.kind.as_str() {
        "slide-x" => (
            "var(--t-dist)".to_string(),
            "0px".to_string(),
            "calc(-1 * var(--t-dist))".to_string(),
            "0px".to_string(),
        ),
        "slide-y" => (
            "0px".to_string(),
            "var(--t-dist)".to_string(),
            "0px".to_string(),
            "calc(-1 * var(--t-dist))".to_string(),
        ),
        _ => ("0px".into(), "0px".into(), "0px".into(), "0px".into()),
    };
    let duration = if t.kind == "none" { 0 } else { t.duration };
    let mut css = format!(
        ":root{{--t-dist:{dist}px;--t-dur:{duration}ms;--t-ease:{};}}\n",
        t.easing
    );
    css.push_str(
        ".slide220{transform:translate(var(--tx,0px),var(--ty,0px)) scale(var(--k,1)) translate(var(--ex,0px),var(--ey,0px));\
opacity:0;visibility:hidden;\
transition:opacity var(--t-dur) var(--t-ease),transform var(--t-dur) var(--t-ease),visibility var(--t-dur);}\n"
            .replace(".slide220", ".slide")
            .as_str(),
    );
    css.push_str(&format!(
        ".slide:not(.active){{--ex:{ex};--ey:{ey};}}\n"
    ));
    if t.direction_aware {
        css.push_str(&format!(
            ".slide.from-top:not(.active){{--ex:{ex_top};--ey:{ey_top};}}\n"
        ));
    }
    css.push_str(".slide.active{--ex:0px;--ey:0px;opacity:1;visibility:visible;}\n");

    // 步骤 / 聚光灯
    css.push_str(
        ".slide.steps-mode [data-step]{opacity:0;translate:0 14px;\
transition:opacity .5s ease,translate .5s ease;}\n\
.slide.steps-mode [data-step][data-step-effect=\"fade\"]{translate:0 0;}\n\
.slide.steps-mode [data-step][data-step-effect=\"none\"]{translate:0 0;transition:none;}\n\
.slide.steps-mode [data-step].shown{opacity:1;translate:0 0;}\n\
.slide.steps-mode [data-step].step-current{box-shadow:0 0 0 1px var(--accent);}\n\
.slide.steps-mode [data-step].active{box-shadow:0 0 0 1px var(--accent),0 0 26px -6px var(--accent);}\n\
.slide.steps-mode.spotlight [data-step].shown:not(.active){opacity:.34;}\n",
    );
    css
}

// ───────────────────────────── 导出文档（单文件） ─────────────────────────────

/// 放映 chrome（进度条 / 导航圆点 / 页码 / 提示条 / 目录面板 / 主题按钮）
/// 导出件与编辑器预览**共用同一份**：预览里看到的和导出后一致。
const CHROME_CSS: &str = r#"/* ── 放映 chrome ──
   全部复用内容色板（--card/--line/--muted/--fg/--accent/--violet/--scrim/--hl-bg），
   注意：参考用的 --ink 在本模型里叫 --fg（同值 #e6edf7）
   不再另建一套 --chrome-*：浅色主题自动跟随，且和参考逐值一致。 */
/* 进度条 = 3px 高的轨道 + 内部渐变填充（参考只有填充段，第 1 页仅 4% 宽，看不见） */
#progress{position:fixed;left:0;top:0;height:3px;width:100%;z-index:30;background:var(--line);}
#progress i{display:block;height:100%;width:0;
  background:linear-gradient(90deg,var(--accent),var(--violet));
  transition:width .26s ease;}
#pg{position:fixed;right:clamp(14px,2.4vw,26px);bottom:clamp(16px,2.6vh,28px);z-index:30;
  font-family:ui-monospace,Menlo,monospace;font-size:12px;color:var(--muted);
  background:var(--card);border:1px solid var(--line);border-radius:999px;
  padding:6px 11px;backdrop-filter:blur(10px);user-select:none;pointer-events:none;}
.chrome-btn{position:fixed;z-index:30;cursor:pointer;
  color:var(--muted);background:var(--card);border:1px solid var(--line);
  backdrop-filter:blur(10px);}
.chrome-btn:hover{color:var(--accent);border-color:var(--accent);}
#theme-btn{right:clamp(14px,2.4vw,26px);top:clamp(14px,2.4vh,26px);width:38px;height:38px;
  border-radius:50%;font-size:16px;color:var(--fg);
  display:grid;place-items:center;padding:0;transition:border-color .2s,transform .2s;}
#theme-btn:hover{border-color:var(--accent);color:var(--fg);transform:rotate(18deg);}
#outline-btn{left:clamp(14px,2.4vw,26px);bottom:clamp(16px,2.6vh,28px);
  font-size:12px;border-radius:999px;padding:6px 12px;}
.nav{position:fixed;left:50%;bottom:clamp(14px,2.4vh,26px);transform:translateX(-50%);z-index:30;
  display:flex;align-items:center;gap:10px;padding:7px 12px;border-radius:999px;
  border:1px solid var(--line);background:var(--card);backdrop-filter:blur(10px);}
.nav button{border:0;background:transparent;color:var(--muted);font:inherit;font-size:12.8px;
  cursor:pointer;padding:6px 10px;border-radius:999px;transition:background .18s,color .18s;}
.nav button:hover:not(:disabled){background:var(--hl-bg);color:var(--accent);}
.nav button:disabled{opacity:.34;cursor:default;}
.dots{display:flex;gap:6px;align-items:center;}
.dots i{width:7px;height:7px;border-radius:50%;background:var(--line);cursor:pointer;
  transition:background .2s,transform .2s,width .2s;}
.dots i:hover{background:var(--muted);}
.dots i.on{background:var(--accent);transform:scale(1.25);}
.dots i.done{background:var(--hl-line);}
.hint{position:fixed;left:50%;bottom:clamp(58px,8vh,78px);transform:translateX(-50%);z-index:29;
  font-size:12px;color:var(--muted);background:var(--card);border:1px solid var(--line);
  border-radius:999px;padding:6px 14px;backdrop-filter:blur(10px);white-space:nowrap;
  opacity:0;transition:opacity .4s;pointer-events:none;}
.hint.show{opacity:1;}
/* 目录面板自身是唯一的滚动容器：条目多了滚这里，网页整体（html/body）不滚 */
#outline{position:fixed;inset:0;display:none;background:var(--scrim);z-index:40;
  overflow-y:auto;overflow-x:hidden;overscroll-behavior:contain;
  padding:clamp(20px,5vh,60px);backdrop-filter:blur(6px);align-content:center;}
#outline.open{display:grid;}
#outline-inner{max-width:760px;width:100%;margin-inline:auto;}
#outline h3{font-size:clamp(16px,1.5vw,19px);font-weight:700;line-height:1.45;
  color:var(--fg);margin:0 0 14px;}
#outline ol{list-style:none;margin:0;padding:0;display:grid;gap:6px;}
#outline li{display:flex;gap:12px;align-items:baseline;padding:10px 14px;border-radius:10px;
  border:1px solid transparent;background:transparent;cursor:pointer;
  color:var(--muted);font-size:clamp(14px,1.2vw,16px);
  transition:border-color .2s,color .2s,background .2s;}
#outline li b{font:12px/1 ui-monospace,Menlo,monospace;opacity:.7;min-width:22px;}
#outline li:hover{background:var(--card);border-color:var(--line);color:var(--fg);}
#outline li.on{border-color:var(--accent);color:var(--accent);}
"#;

const EXPORT_CSS: &str = r#"html,body{height:100%;overflow:hidden;background:var(--bg,#0b1220);}
/* 导出件禁止选中文字（点击/拖拽不出现选区高亮） */
html,body{-webkit-user-select:none;user-select:none;}
.deck{position:fixed;inset:0;}
.slide{display:block;position:absolute;left:0;top:0;transform-origin:0 0;}
/* chrome 元素在画布之外，必须让 body 继承正文字体，否则回退成 Times（提示条会宽 20px） */
html,body{font-family:var(--font-body);}

/* @@CHROME@@ */
/* 交互（S5）：点击聚焦 / 折叠 / 折叠隐藏 */
[data-action="focus"],[data-fold]{cursor:pointer;}
[data-action="focus"].active{border-color:var(--accent);
  box-shadow:0 0 0 1px var(--accent),0 0 26px -6px var(--accent);transform:translateY(-2px);}
.slide.spotlight [data-action="focus"]:not(.active){opacity:.34;}
.fold-hidden{display:none !important;}

@media print{
  html,body{height:auto;overflow:visible;background:#fff;}
  .fold-hidden{display:block !important;}
  .deck{position:static;}
  .slide{display:block !important;position:relative;left:auto;top:auto;transform:none !important;
         opacity:1 !important;visibility:visible !important;
         page-break-after:always;break-after:page;}
  .slide.steps-mode [data-step]{opacity:1 !important;translate:0 0 !important;}
  .slide.steps-mode.spotlight [data-step].shown:not(.active){opacity:1 !important;}
  #pg,#progress,.nav,.dots,.hint,.chrome-btn,#outline{display:none !important;}
}
"#;

/// 单文件 HTML：所有页 + 翻页 / 适应窗口 / 全屏 / 打印，无任何外部依赖
///
/// 方案用工程的默认方案（`theme.mode`）；GUI 的「导出」走
/// `export_document_with_scheme`，带上「正在查看」的方案。
#[allow(dead_code)]
pub fn export_document(deck: &Deck) -> String {
    let mode = deck.default_scheme();
    export_document_with_scheme(deck, &mode, true)
}

/// 指定方案 id 渲染整份导出 HTML。
///
/// `remember` 为 false 时忽略 localStorage，保证 `mode` 就是最终生效的方案。
/// 各主题的设计约束 → JSON（`<script type="application/json" id="theme-design">`）。
/// 内容是 `{ "<方案 id>": { principles, color{…}, spec{…} }, … }`；只收有 `design` 的方案。
fn theme_design_json(deck: &Deck) -> String {
    let mut map = serde_json::Map::new();
    for (id, _label, _deletable) in deck.scheme_list() {
        if let Some(sch) = deck.scheme(&id) {
            if !sch.design.is_empty() {
                if let Ok(v) = serde_json::to_value(&sch.design) {
                    map.insert(id, v);
                }
            }
        }
    }
    if map.is_empty() {
        return String::new();
    }
    serde_json::to_string(&serde_json::Value::Object(map))
        .unwrap_or_default()
        .replace("</", "<\\/")
}

pub fn export_document_with_scheme(deck: &Deck, mode: &str, remember: bool) -> String {
    let extra = format!(
        "{}{}",
        EXPORT_CSS.replace("/* @@CHROME@@ */", CHROME_CSS),
        transition_css(deck)
    );
    let boot = theme_boot_script(mode, remember && deck.theme.remember);
    let mut s = head(deck, &deck.meta.title, &extra, Some(&boot), mode);
    // 设计约束（设计原则 / 配色原则 / PPT 设计规范）原样嵌进导出件，供人/工具读，不参与渲染
    if !theme_design_json(deck).is_empty() {
        s.push_str(&format!(
            "<script type=\"application/json\" id=\"theme-design\">{}</script>\n",
            theme_design_json(deck)
        ));
    }
    s.push_str("<div class=\"deck\">\n");
    for slide in &deck.slides {
        s.push_str(&slide_html(deck, slide));
    }
    s.push_str("</div>\n");
    if !deck.css.trim().is_empty() {
        s.push_str("<style id=\"user-css\">");
        s.push_str(&safe_css(&webkit_prefix_css(&deck.css)));
        s.push_str("</style>\n");
    }
    if !deck.js.trim().is_empty() {
        s.push_str("<script>\ntry {\n");
        s.push_str(&deck.js.replace("</script", "<\\/script"));
        s.push_str("\n} catch (e) { console.error('deck.js:', e); }\n</script>\n");
    }
    // ── 放映 chrome 标记（按 deck.chrome 开关） ──
    let c = &deck.chrome;
    let has_light = !deck.theme.light.is_empty(); // 仍有其它用途时保留
    if c.progress {
        s.push_str("<div id=\"progress\"><i></i></div>\n");
    }
    if c.nav || c.dots {
        s.push_str("<div class=\"nav\">\n");
        if c.nav {
            s.push_str("  <button data-nav=\"prev\" aria-label=\"上一页\">‹</button>\n");
        }
        if deck.autoplay.enabled {
            s.push_str("  <button data-nav=\"play\" aria-label=\"自动播放\">▶</button>\n");
        }
        if c.dots {
            s.push_str("  <div class=\"dots\"></div>\n");
        }
        if c.nav {
            s.push_str("  <button data-nav=\"next\" aria-label=\"下一页\">›</button>\n");
        }
        s.push_str("</div>\n");
    }
    if c.counter {
        s.push_str("<div id=\"pg\"></div>\n");
    }
    if c.outline {
        s.push_str("<button id=\"outline-btn\" class=\"chrome-btn\" aria-label=\"打开目录\">☰ 目录</button>\n");
        s.push_str("<div id=\"outline\"><div id=\"outline-inner\"><h3>目录</h3><ol></ol></div></div>\n");
    }
    let scheme_ids: Vec<String> = deck
        .scheme_list()
        .into_iter()
        .filter(|(id, _, _)| deck.scheme_exists(id))
        .map(|(id, _, _)| id)
        .collect();
    if scheme_ids.len() > 1 {
        s.push_str("<button id=\"theme-btn\" class=\"chrome-btn\" aria-label=\"切换方案\">☀</button>\n");
    }
    if c.hint {
        s.push_str("<div class=\"hint\">←/→ 翻页 · P 播放 · T 主题 · O 目录 · F 全屏</div>\n");
    }

    let cfg = format!(
        "{{progress:{},dots:{},counter:{},nav:{},outline:{},hint:{},theme:{},remember:{}}}",
        c.progress, c.dots, c.counter, c.nav, c.outline, c.hint, has_light, deck.theme.remember
    );
    let ap_cfg = format!(
        "{{enabled:{},autoStart:{},autoStartDelay:{},defaultDuration:{},slideDelay:{},slides:{}}}",
        deck.autoplay.enabled,
        deck.autoplay.auto_start,
        n(deck.autoplay.auto_start_delay),
        n(deck.autoplay.default_duration),
        n(deck.autoplay.slide_delay),
        serde_json::to_string(&deck.autoplay.slides).unwrap_or_else(|_| "{}".into()),
    );
    let js = EXPORT_JS
        .replace("__W__", &n(deck.meta.w))
        .replace("__H__", &n(deck.meta.h))
        .replace("__CFG__", &cfg)
        .replace("__AP__", &ap_cfg)
        .replace(
            "__SCHEMES__",
            &serde_json::to_string(&scheme_ids).unwrap_or_else(|_| "[\"dark\"]".into()),
        );
    s.push_str("<script>\n");
    s.push_str(&js);
    s.push_str("\n</script>\n</body>\n</html>\n");
    s
}

#[cfg(test)]
mod prefix_tests {
    use super::webkit_prefix_css;

    #[test]
    fn adds_webkit_duplicate_before_standard() {
        let out = webkit_prefix_css(".a{transform:scale(2);backdrop-filter:blur(4px);color:red;}");
        assert!(out.contains("-webkit-transform:scale(2);transform:scale(2);"), "{out}");
        assert!(out.contains("-webkit-backdrop-filter:blur(4px);backdrop-filter:blur(4px);"), "{out}");
        // 不需要前缀的属性原样保留
        assert!(out.contains("color:red;"));
        assert!(!out.contains("-webkit-color"));
    }

    #[test]
    fn keeps_custom_props_selectors_and_at_rules() {
        let out = webkit_prefix_css(":root{--w:1280px;}@media print{.s{transform:none!important;}}");
        assert!(out.contains("--w:1280px;"), "{out}");
        assert!(!out.contains("-webkit---w"), "{out}");
        assert!(out.contains("@media print{.s{-webkit-transform:none!important;transform:none!important;}}"), "{out}");
    }

    #[test]
    fn does_not_break_strings_or_urls_with_semicolons() {
        let out = webkit_prefix_css(r#".a{content:"x;y";background:url(a;b.png);user-select:none;}"#);
        assert!(out.contains(r#"content:"x;y";"#), "{out}");
        assert!(out.contains("background:url(a;b.png);"), "{out}");
        assert!(out.contains("-webkit-user-select:none;user-select:none;"), "{out}");
    }

    #[test]
    fn idempotent_and_skips_existing_prefix() {
        let once = webkit_prefix_css(".a{-webkit-transform:none;transform:none;}");
        assert_eq!(once.matches("-webkit-transform").count(), 1, "{once}");
        let twice = webkit_prefix_css(&once);
        assert_eq!(twice.matches("-webkit-transform").count(), 1, "{twice}");
    }
}

#[cfg(test)]
mod theme_mode_tests {
    use super::{export_document, export_document_with_scheme, preview_shell_with_scheme};
    use crate::model::{Deck, Theme};

    #[test]
    fn motion_css_sweeps_only_cover_title_and_respects_switch() {
        let mut deck = Deck::default();
        deck.slides =
            crate::model::slides_from_markdown("# 封面\n\n`标签`\n\n## 章节\n\n### 内容页\n\n- 要点\n\n# THANKS\n\n> 感谢观看\n");
        let css = super::theme_css(&deck);
        // ① 光影只作用于「首页（data-type=cover）的标题」——不是整页文字
        assert!(css.contains("@keyframes mTextSweep{"), "应有文字光带关键帧");
        assert!(
            css.contains("html[data-theme=\"dark\"] .slide.active[data-type=\"cover\"] .c-h1-grad > .tx > span{"),
            "渐变主题：动封面标题自己的渐变"
        );
        assert!(
            css.contains("html[data-theme=\"dark\"] .slide.active[data-type=\"cover\"] .c-h1:not(.c-h1-grad) > .tx > span{"),
            "渐变主题：普通纯色封面标题用光带"
        );
        assert!(
            css.contains("html[data-theme=\"jbf-blue\"] .slide.active[data-type=\"cover\"] .c-h1 > .tx > span{"),
            "纯色主题（jbf-blue）：封面标题一律光带"
        );
        // 尾页（thanks）同样加光带
        assert!(
            css.contains("html[data-theme=\"dark\"] .slide.active[data-type=\"thanks\"] .c-h1-grad > .tx > span{"),
            "尾页也要有光带"
        );
        assert!(
            css.contains("html[data-theme=\"jbf-blue\"] .slide.active[data-type=\"thanks\"] .c-h1 > .tx > span{"),
            "纯色主题的尾页也要有光带"
        );
        // 往返：左→右，再右→左（alternate）。band 里一定是 `alternate`
        assert!(
            css.contains("animation:mTextSweep var(--m-glow-dur,16s) linear infinite alternate;"),
            "光带要 alternate 往返（左→右、右→左）"
        );
        assert!(!css.contains(".slide.active .el-text"), "不能扫整页文字（只扫封面标题）");
        assert!(css.contains("linear-gradient(90deg,currentColor 0%,currentColor 36%,"), "光带底色用 currentColor");
        assert!(css.contains("animation:mTextSweep var(--m-glow-dur,16s) linear infinite"), "时长来自主题");
        // 方向必须是「左 → 右」：background-position 的百分比越大，背景图越靠左，
        // 所以 keyframes 要**递减**（95% → 5%）才对；写成 -150% → 250% 会变成从右往左（踩过）
        assert!(
            css.contains("@keyframes mTextSweep{from{background-position:95% 0}to{background-position:5% 0}}"),
            "光带必须从左扫到右（position 递减）"
        );
        assert!(css.contains("background-size:300% 100%"), "亮带整轮都在文字内扫过");
        // ② 背景不动：不生成背景光斑层
        assert!(!css.contains("mGlowDiag"), "不该有背景光斑");
        assert!(!css.contains(".slide::before{"), "不该有 .slide::before 光斑层");
        // ③ 内置类 m-shimmer / m-breathe
        assert!(css.contains(".c-m-shimmer{") && css.contains(".c-m-breathe{"));
        // ④ 四条硬闸门：**每条选择器都带前缀**（`html.no-anim a, b` 只给第一条加前缀 → b 无条件命中）
        for line in css.lines() {
            if line.starts_with("html.no-anim ") || line.starts_with("html.editing ") {
                for part in line.split('{').next().unwrap_or("").split(',') {
                    let p = part.trim();
                    assert!(
                        p.starts_with("html.no-anim ") || p.starts_with("html.editing "),
                        "闸门选择器漏了前缀：{p}"
                    );
                }
            }
        }
        assert!(css.contains("@media (prefers-reduced-motion: reduce){") && css.contains("@media print{"));
        // ④ᵇ 光带速度自适应：封面标题的元素规则里写入 `--m-glow-dur = 框宽 / speed`
        let html = super::export_document(&deck);
        let cover_title = deck.slides[0]
            .elements
            .iter()
            .find(|e| super::is_cover_title_el(e))
            .expect("封面应有 h1 标题");
        let w = cover_title.frame.w;
        let speed = deck
            .scheme(&deck.default_scheme())
            .unwrap()
            .design
            .spec
            .motion
            .unwrap()
            .glow
            .unwrap()
            .speed
            .unwrap();
        let want = format!("--m-glow-dur:{}s;", super::n((w / speed).clamp(5.0, 40.0)));
        assert!(
            html.contains(&format!(".e-{}{{{}", super::css_class(&cover_title.id), want)),
            "封面标题应按宽度写入时长（宽度 {w} / 速度 {speed} → {want}）"
        );
        // 尾页（thanks）的标题同样写入按宽度算的时长
        let thanks_slide = deck
            .slides
            .iter()
            .find(|s| s.eff_type() == "thanks")
            .expect("应有尾页");
        if let Some(t_el) = thanks_slide.elements.iter().find(|e| super::is_cover_title_el(e)) {
            let want_t = format!("--m-glow-dur:{}s;", super::n((t_el.frame.w / speed).clamp(5.0, 40.0)));
            assert!(
                html.contains(&format!(".e-{}{{{}", super::css_class(&t_el.id), want_t)),
                "尾页标题也要写时长（{want_t}）"
            );
        }
        // 非封面/尾页的标题不写（光带本来就只作用于首页与尾页标题）
        let off_ids: Vec<String> = deck
            .slides
            .iter()
            .filter(|s| !matches!(s.eff_type(), "cover" | "thanks"))
            .flat_map(|s| s.elements.iter().filter(|e| super::is_cover_title_el(e)).map(|e| e.id.clone()))
            .collect();
        for id in off_ids {
            assert!(!html.contains(&format!(".e-{}{{--m-glow-dur", super::css_class(&id))));
        }

        // ⑤ 关掉总开关 → 一条动效都不发
        deck.theme.motion = false;
        let off = super::theme_css(&deck);
        for k in ["mTextSweep", "mGlowDiag", "c-m-shimmer", "c-m-breathe", "no-anim", "prefers-reduced-motion"] {
            assert!(!off.contains(k), "关掉后不该还有 {k}：{off}");
        }
    }

    #[test]
    fn title_gradient_is_text_gradient_not_element_background() {
        // 封面：`h1` + 内置渐变类 `h1-grad`（deck 不写 styles["h1-grad"]，走 builtin_styles）
        let mut deck = Deck::default();
        deck.slides = crate::model::slides_from_markdown_with(
            "# 封面标题\n\n`标签`\n\n> 副标题\n\n- 甲\n\n## 内容页\n\n- 要点\n\n# THANKS\n\n> 感谢观看\n",
            "dark",
        );
        assert_eq!(deck.slides[0].elements[1].classes, vec!["h1".to_string(), "h1-grad".to_string()]);

        let html = export_document(&deck);
        // ① 渐变只发给 `.c-h1-grad > .tx > span`（文字），元素本身那条规则里没有 background
        assert!(
            html.contains(".c-h1-grad > .tx > span{background:linear-gradient(90deg, var(--fg), var(--accent) 45%, var(--violet));"),
            "渐变应落在内层 span 上"
        );
        // 元素级 `.c-h1-grad{…}` 要么不出现（渐变类的 own 声明为空），要么不含任何 background；
        // 无论哪种，都不存在「把渐变铺在元素背景上」的规则
        let mut base_rules = 0usize;
        for (i, _) in html.match_indices(".c-h1-grad{") {
            let ctx = &html[..i];
            if ctx.rfind("html[data-theme").map(|p| p + 40 > i).unwrap_or(false) {
                continue; // 方案级覆盖（`html[data-theme=…] .c-h1-grad{…}`）在后面单独看
            }
            base_rules += 1;
            let body = html[i..].split('}').next().unwrap_or("");
            assert!(!body.contains("background:"), "元素本身不该有 background：{body}");
            assert!(!body.contains("linear-gradient"), "渐变不该铺在元素背景上：{body}");
        }
        assert!(
            !html.contains(".c-h1-grad{background") && !html.contains(".c-h1-grad{background-image"),
            "h1-grad 的 background 只能出现在 `> .tx > span` 上（基准规则数={base_rules}）"
        );

        // ② span 规则带 background-clip:text + 透明文字填充
        assert!(html.contains("-webkit-background-clip:text;background-clip:text;color:transparent;"));

        // ③ 纯色方案（jbf-blue）必须连 span 一起压住内置渐变 —— 否则「改成纯色标题」只压到元素层
        assert!(
            html.contains("html[data-theme=\"jbf-blue\"] .c-h1-grad{"),
            "方案应在元素层覆盖 h1-grad"
        );
        assert!(
            html.contains("html[data-theme=\"jbf-blue\"] .c-h1-grad > .tx > span{"),
            "方案必须在 span 层覆盖 h1-grad（内置类也要）"
        );
        // ④ 尾页同样挂渐变类
        assert_eq!(
            deck.slides[2].elements[0].classes,
            vec!["h1".to_string(), "h1-grad".to_string()]
        );
        assert!(deck.slides[2].elements[0].frame.y + 64.0 < 720.0);
    }

    #[test]
    fn hover_group_emits_shared_hover_selectors() {
        // 同一 hoverGroup 的 a / b：悬停 b 也要让 a 套上 a 自己的 states.hover
        let mut deck = Deck::default();
        deck.slides.push(crate::model::Slide {
            id: "s1".into(),
            layout: "content".into(),
            kind: String::new(),
            name: String::new(),
            step_mode: String::new(),
            spotlight: false,
            notes: String::new(),
            elements: Vec::new(),
        });
        let slide = deck.slides.last_mut().unwrap();
        for (id, group, cy) in [("a", "g1", 100.0), ("b", "g1", 200.0), ("c", "", 300.0)] {
            let mut el = crate::model::Element {
                id: id.into(),
                frame: crate::model::Frame { x: 0.0, y: cy, w: 100.0, h: 40.0, rot: 0.0 },
                props: crate::model::Props::Shape { fill: "#111111".into(), radius: 8.0 },
                style: crate::model::StyleMap::new(),
                classes: Vec::new(),
                step: 0,
                focusable: false,
                step_effect: String::new(),
                action: None,
                focus_group: String::new(),
                hover_group: group.into(),
                foldable: None,
                states: None,
                transition: None,
            };
            let mut hover = crate::model::StyleMap::new();
            hover.insert("border-color".into(), "#22d3ee".into());
            el.states = Some(crate::model::States { hover, active: crate::model::StyleMap::new() });
            slide.elements.push(el);
        }
        let html = export_document(&deck);
        // 自己 hover
        assert!(html.contains(".e-a:hover"), "缺少自身 hover 规则");
        // 同组：b hover 也让 a / 反之亦然
        assert!(html.contains(".stage:has(.e-b:hover) .e-a"), "缺少 b→a 的组内 hover");
        assert!(html.contains(".stage:has(.e-a:hover) .e-b"), "缺少 a→b 的组内 hover");
        // 不在组里的 c 只有自己
        assert!(html.contains(".e-c:hover"));
        assert!(!html.contains(".stage:has(.e-c:hover)"), "c 不在组里，不该出现组选择器");
        // 属性输出
        assert!(html.contains("data-hover-group=\"g1\""));
    }

    #[test]
    fn preview_and_export_use_requested_scheme_not_default() {
        let mut deck = Deck::default();
        deck.theme.mode = "dark".into();
        deck.theme.remember = true;
        // 「正在查看」的方案 ≠ 默认方案时，导出/预览的 data-theme 必须是正在查看的那个
        let html = export_document_with_scheme(&deck, "light", false);
        assert!(html.contains("data-theme=\"light\""), "head 没写 light");
        assert!(
            html.contains("dataset.theme=(s||m)") && html.contains("r=false"),
            "remember 关不掉：localStorage 会顶掉正在查看的方案"
        );
        let shell = preview_shell_with_scheme(&deck, 0, "light");
        assert!(shell.contains("data-theme=\"light\""));
        // 默认导出仍用 deck.theme.mode
        let def = export_document(&deck);
        assert!(def.contains("data-theme=\"dark\""));
        // 居中偏移走 --tx/--ty（设备像素取整），不再用 translate(-50%,-50%) 分数偏移
        assert!(html.contains("translate(var(--tx,0px),var(--ty,0px)) scale(var(--k,1))"));
        assert!(!html.contains("translate(-50%,-50%)"));
        assert!(html.contains("setProperty('--tx'"));
        // 编辑壳的 #fit 也改成 0/0 + transform-origin 0 0（平移由 JS 取整）
        assert!(shell.contains("#fit{position:absolute;left:0;top:0;"));
        // 锐利缩放（k 吸附）常开，不再有开关/占位符
        assert!(!html.contains("__CRISP__") && !shell.contains("__CRISP__"));
        assert!(html.contains("k*0.92") && shell.contains("k * 0.92"));
        assert!(html.contains("crispScale") && shell.contains("crispScale"));
        assert!(!shell.contains("setCrisp"));
        let _ = Theme::default();
    }
}

#[cfg(test)]
mod image_render_tests {
    use super::{esc_attr, img_uri, slide_html};
    use crate::model::{Deck, Element, Frame, Props, StyleMap};
    use std::sync::Arc;

    fn deck_with_image(src: &str, alt: &str, fit: &str) -> Deck {
        let mut deck = Deck::default();
        deck.assets.insert(
            "9f2c1a4b7d0e5f38".into(),
            Arc::from("data:image/png;base64,QUJD"),
        );
        deck.slides = vec![crate::model::make_slide("content", "s1", "标题", "正文")];
        deck.slides[0].elements.push(Element {
            id: "s1-x9".into(),
            frame: Frame { x: 10.0, y: 20.0, w: 300.0, h: 200.0, rot: 0.0 },
            props: Props::Image {
                src: src.into(),
                alt: alt.into(),
                fit: fit.into(),
                radius: 12.0,
                pos: "50% 30%".into(),
                nat: vec![640.0, 360.0],
            },
            style: StyleMap::new(),
            classes: Vec::new(),
            step: 0,
            focusable: false,
            step_effect: String::new(),
            action: None,
            focus_group: String::new(),
            hover_group: String::new(),
            foldable: None,
            states: None,
            transition: None,
        });
        deck
    }

    #[test]
    fn image_element_renders_inline_data_uri() {
        let deck = deck_with_image("asset:9f2c1a4b7d0e5f38", "架构图", "cover");
        let html = slide_html(&deck, &deck.slides[0]);
        // 元素类与 data-type（IDE_JS 靠它判断等比缩放）
        assert!(html.contains("el el-image e-s1-x9"), "{html}");
        assert!(html.contains("data-type=\"image\""));
        // 尺寸/圆角/两个 CSS 变量（object-fit / object-position）
        assert!(html.contains("border-radius:12px;--img-fit:cover;--img-pos:50% 30%;"));
        // 图片本体：data URI + 无障碍 + 禁止原生拖拽
        assert!(html.contains("src=\"data:image/png;base64,QUJD\""));
        assert!(html.contains("alt=\"架构图\""));
        assert!(html.contains("draggable=\"false\""));
        // BASE_CSS 里有 object-fit/pointer-events 规则（BASE_CSS 在 head 里，不在 slide_html 输出里）
        let css = super::BASE_CSS;
        assert!(css.contains("object-fit:var(--img-fit,contain)"));
        assert!(css.contains("pointer-events:none;user-select:none;-webkit-user-drag:none"));
        assert!(css.contains(".el-image-miss{"));
        // 绝不把 SVG 内容内联进 DOM：这里只允许 <img>
        assert!(!html.contains("<svg"));
    }

    #[test]
    fn image_data_uri_src_passes_through_and_alt_is_attr_escaped() {
        let deck = deck_with_image(
            "data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=",
            "a\"b'c<d>e&f",
            "fill",
        );
        let html = slide_html(&deck, &deck.slides[0]);
        assert!(html.contains("src=\"data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=\""));
        // alt 里的引号/尖括号必须转义（否则破属性 = XSS 面）
        assert!(html.contains("alt=\"a&quot;b&#39;c&lt;d&gt;e&amp;f\""), "{html}");
        assert!(html.contains("--img-fit:fill;"));
        assert_eq!(esc_attr("a\"b"), "a&quot;b");
    }

    #[test]
    fn missing_asset_renders_placeholder_not_blank() {
        let deck = deck_with_image("asset:0000000000000000", "缺的图", "contain");
        let html = slide_html(&deck, &deck.slides[0]);
        assert!(html.contains("el-image-miss"), "{html}");
        assert!(html.contains("图片缺失"));
        assert!(html.contains("缺的图"));
        assert!(!html.contains("<img"));
        // img_uri 的三条分支
        assert!(img_uri(&deck, "asset:9f2c1a4b7d0e5f38").is_some());
        assert!(img_uri(&deck, "asset:0000000000000000").is_none());
        assert!(img_uri(&deck, "data:image/gif;base64,AAA").is_some());
        assert!(img_uri(&deck, "assets/x.png").is_none());
    }

    #[test]
    fn animated_svg_is_inlined_but_static_svg_stays_img() {
        use base64::Engine;
        let enc = |t: &str| {
            format!(
                "data:image/svg+xml;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(t)
            )
        };
        let anim = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="10" height="10"><rect width="10" height="10" fill="#0af"><animate attributeName="x" values="0;5;0" dur="1s" repeatCount="indefinite"/></rect></svg>"##;
        let still = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#0af"/></svg>"##;

        // 动画 SVG → 内联进 DOM（WebKit 不会在 <img> 里播 SMIL）
        let mut d1 = deck_with_image(&enc(anim), "动图", "cover");
        d1.slides[0].elements[1].props = crate::model::Props::Image {
            src: enc(anim),
            alt: "动图".into(),
            fit: "cover".into(),
            radius: 0.0,
            pos: "50% 50%".into(),
            nat: vec![10.0, 10.0],
        };
        let html = slide_html(&d1, &d1.slides[0]);
        assert!(html.contains("<svg xmlns="), "动画 SVG 应该内联：{html}");
        assert!(html.contains("preserveAspectRatio=\"xMidYMid slice\""), "{html}");
        assert!(html.contains("aria-label=\"动图\""), "{html}");
        assert!(!html.contains("<img"), "内联后不该再有 img");

        // 静态 SVG → 仍然走 <img>（零改动）
        let mut d2 = deck_with_image(&enc(still), "静图", "contain");
        d2.slides[0].elements[1].props = crate::model::Props::Image {
            src: enc(still),
            alt: "静图".into(),
            fit: "contain".into(),
            radius: 0.0,
            pos: "50% 50%".into(),
            nat: vec![10.0, 10.0],
        };
        let html2 = slide_html(&d2, &d2.slides[0]);
        assert!(html2.contains("<img src=\"data:image/svg+xml;base64,"), "{html2}");
        assert!(!html2.contains("<svg xmlns="), "静态 SVG 不该内联");

        // 带脚本的动画 SVG → 不清洗不过 → 退回 <img>（不把脚本注进 DOM）
        let evil = r##"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect><animate attributeName="x" values="0;1" dur="1s"/></rect></svg>"##;
        let mut d3 = deck_with_image(&enc(still), "坏图", "contain");
        d3.slides[0].elements[1].props = crate::model::Props::Image {
            src: enc(evil),
            alt: "坏图".into(),
            fit: "contain".into(),
            radius: 0.0,
            pos: "50% 50%".into(),
            nat: vec![10.0, 10.0],
        };
        let html3 = slide_html(&d3, &d3.slides[0]);
        assert!(!html3.contains("<script>alert"), "脚本不能进 DOM");
        assert!(html3.contains("<img src=\"data:image/svg+xml;base64,"), "应退回 img");
    }

    #[test]
    fn page_budget_falls_back_to_placeholder() {
        // 一张超预算的图 → 后续图片渲染成占位框（不静默产出巨无霸 HTML）
        let mut deck = deck_with_image("asset:9f2c1a4b7d0e5f38", "图", "contain");
        let big = format!("data:image/png;base64,{}", "A".repeat(crate::model::IMG_PAGE_BUDGET));
        deck.assets.insert("1111222233334444".into(), Arc::from(big.as_str()));
        deck.slides[0].elements.push(Element {
            id: "s1-x10".into(),
            frame: Frame { x: 0.0, y: 0.0, w: 100.0, h: 100.0, rot: 0.0 },
            props: Props::Image {
                src: "asset:1111222233334444".into(),
                alt: String::new(),
                fit: "contain".into(),
                radius: 0.0,
                pos: "50% 50%".into(),
                nat: Vec::new(),
            },
            style: StyleMap::new(),
            classes: Vec::new(),
            step: 0,
            focusable: false,
            step_effect: String::new(),
            action: None,
            focus_group: String::new(),
            hover_group: String::new(),
            foldable: None,
            states: None,
            transition: None,
        });
        let html = slide_html(&deck, &deck.slides[0]);
        assert!(html.contains("超出单页 12 MB 预算"), "{html}");
        // 小图（前面的元素）仍然正常渲染
        assert!(html.contains("src=\"data:image/png;base64,QUJD\""));
    }
}
