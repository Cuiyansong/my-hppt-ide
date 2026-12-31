//! 工程数据模型：JSON 是唯一真相，渲染与导出都从它派生。
//!
//! 相对 A2 原型补上的东西（那轮验证抓出的静默丢失点）：
//!   · 元素类型由 `props.type` 单一来源决定，不再有独立的 kind 字段
//!   · 颜色字段必须通过 `valid_color` 校验（`#rrggbb` / `var(--x)`）
//!   · id 唯一性由 `validate` 检查
//!   · 版式生成器给出规范 id，避免重复

use serde::{Deserialize, Serialize};

pub const CANVAS_W: f32 = 1280.0;
pub const CANVAS_H: f32 = 720.0;

/// 画布比例预设：16:9（默认）与 4:3，各配一个常规像素尺寸
pub const RATIO_16_9: (&str, f32, f32) = ("16:9", 1280.0, 720.0);
pub const RATIO_4_3: (&str, f32, f32) = ("4:3", 1024.0, 768.0);
pub const RATIOS: [(&str, f32, f32); 2] = [RATIO_16_9, RATIO_4_3];

// ───────────────────────────── 模型 ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deck {
    /// 工程文件格式版本（字符串，跟 `docs/deck.schema.json` 根级 version 同步维护）
    #[serde(default = "default_version", deserialize_with = "de_version")]
    pub version: String,
    #[serde(default)]
    pub meta: Meta,
    #[serde(default)]
    pub theme: Theme,
    /// 用户写的 CSS（样式控制台那份），跟着工程走，导出时一并带上
    #[serde(default)]
    pub css: String,
    /// 用户写的 JS（脚本控制台那份），每次渲染后运行；导出时一并带上
    #[serde(default)]
    pub js: String,
    /// 命名样式（类）：名字 → CSS 声明，渲染成 `.c-{name}{…}`，元素用 `classes` 引用
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub styles: std::collections::BTreeMap<String, StyleMap>,
    /// 放映界面（chrome）开关：进度条 / 圆点 / 计数器 / 翻页按钮 / 目录 / 提示条
    #[serde(default)]
    pub chrome: Chrome,
    /// 翻页过渡
    #[serde(default)]
    pub transition: Transition,
    /// 自动播放（`P` 键 / 播放按钮）
    #[serde(default)]
    pub autoplay: Autoplay,
    /// 概要大细（Markdown 文本）：**内容层的真相**，随工程一起保存/打开。
    /// 空字符串不序列化，旧工程文件无需迁移。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub outline: String,
    /// 图片资产表：内容哈希（sha256 前 16 位 hex）→ 完整 `data:image/<mime>;base64,…`。
    ///
    /// 图片字节**直接装在工程文件里**（单文件，搬移/发送不丢图）。元素用 `src:"asset:<hash>"`
    /// 引用本表，所以元素行只有几十字节、同图天然去重、喂大模型时整表剔除即可（不必扫 base64）。
    /// 空表不序列化 → 没有图片的老工程序列化结果一字不变。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub assets: std::collections::BTreeMap<String, std::sync::Arc<str>>,
    #[serde(default)]
    pub slides: Vec<Slide>,
}

/// 翻页过渡：`type` 决定方向，`distance`/`duration` 决定幅度与时长
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    #[serde(default = "d_t_type", rename = "type")]
    pub kind: String,
    #[serde(default = "d_t_distance")]
    pub distance: f32,
    #[serde(default = "d_t_duration")]
    pub duration: u32,
    #[serde(default = "d_t_easing")]
    pub easing: String,
    /// 前进从下/右进、后退从上/左进
    #[serde(default = "yes", rename = "directionAware")]
    pub direction_aware: bool,
}

fn d_t_type() -> String {
    "slide-y".into()
}
fn d_t_distance() -> f32 {
    14.0
}
fn d_t_duration() -> u32 {
    340
}
fn d_t_easing() -> String {
    "ease".into()
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            kind: d_t_type(),
            distance: d_t_distance(),
            duration: d_t_duration(),
            easing: d_t_easing(),
            direction_aware: true,
        }
    }
}

/// 标题级别类名：Markdown `#`…`#####` → `h1`…`h5`。
///
/// 这 5 个类名**永远可用**（不用写进 `deck.styles`）：默认排版来自
/// `builtin_headings()`，`theme.headings` 可逐级覆盖，`deck.styles["h1"]` /
/// `scheme.styles["h1"]` 还能再叠（权重：内置 < deck.styles < scheme.styles < deck.css）。
pub const HEADING_LEVELS: [&str; 5] = ["h1", "h2", "h3", "h4", "h5"];

/// 兜底字体栈：**Apple（macOS/iOS）+ Windows 的系统字体优先**，再带常见中文与 Linux 兜底。
///
/// 逐字形降级：列表里第一个“装了”的字体生效，所以混写三大平台没问题 ——
/// macOS 命中 `-apple-system` / `PingFang SC`，Windows 命中 `"Segoe UI"` / `"Microsoft YaHei"`。
/// 末尾必须有通用族（`sans-serif`/`serif`/`monospace`），否则缺字体时浏览器会回退成 Times。
pub const FALLBACK_SANS: &str = r#"system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "Helvetica Neue", Arial, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Microsoft YaHei", "Noto Sans SC", sans-serif"#;
pub const FALLBACK_SERIF: &str =
    r#"Georgia, "Times New Roman", "Songti SC", STSong, SimSun, "NSimSun", "Noto Serif SC", serif"#;
pub const FALLBACK_MONO: &str =
    r#"ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Cascadia Mono", "Courier New", monospace"#;

/// 通用族（写在末尾就够降级了）
const GENERIC_FAMILIES: [&str; 11] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "emoji",
];

/// 把用户写的 `font-family` 值规范化成**带降级链**的字体栈：
///
/// * 空 → 默认无衬线栈（[`FALLBACK_SANS`]）
/// * `var(--x)` 之类 → 原样返回（交给 CSS 变量）
/// * 含 `;{}<>\` 等危险字符 → 剔掉（避免打穿 `<style>`）
/// * 多词字体名没加引号的自动补引号（`Microsoft YaHei` → `"Microsoft YaHei"`）
/// * 末尾已有通用族（`sans-serif` / `serif` / `monospace` / `system-ui` …）→ 原样返回
/// * 否则按字体名的“味道”补降级链：等宽 / 衬线 / 无衬线（中文 + 三大平台常见字体兜底）
///
/// 这样用户浏览器缺字体时，一定会降级到最常用的系统字体，而不是变成默认的 Times。
pub fn font_stack(value: &str) -> String {
    let raw: String = value
        .chars()
        .filter(|c| !matches!(c, ';' | '{' | '}' | '<' | '>' | '\\' | '\n' | '\r' | '\0'))
        .collect();
    let raw = raw.trim();
    if raw.is_empty() {
        return FALLBACK_SANS.to_string();
    }
    if raw.contains("var(") || raw.contains("inherit") || raw.contains("initial") {
        return raw.to_string();
    }
    // 按逗号切（引号里的逗号不切），逐个 trim + 给多词名字补引号
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in raw.chars() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    cur.push(c);
                } else if c == ',' {
                    parts.push(cur.trim().to_string());
                    cur = String::new();
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    let parts: Vec<String> = parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|p| {
            let bare = p.trim_matches(|c| c == '"' || c == '\'');
            let is_generic = GENERIC_FAMILIES.contains(&bare.to_ascii_lowercase().as_str());
            if is_generic {
                p
            } else if p.starts_with('"') || p.starts_with('\'') {
                p
            } else if bare.chars().any(|c| c.is_whitespace()) {
                format!("\"{bare}\"")
            } else {
                p
            }
        })
        .collect();
    if parts.is_empty() {
        return FALLBACK_SANS.to_string();
    }
    let last = parts
        .last()
        .map(|p| p.trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase())
        .unwrap_or_default();
    let mut out = parts.join(", ");
    if GENERIC_FAMILIES.contains(&last.as_str()) {
        return out;
    }
    // 猜“味道”：等宽 / 衬线 / 无衬线，补一条对应降级链
    let probe = raw.to_ascii_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| probe.contains(k));
    let tail = if has(&["mono", "code", "consolas", "menlo", "courier", "jetbrains", "firacode"]) {
        FALLBACK_MONO
    } else if has(&[
        "serif", "songti", "simsun", "ming", "kai", "times", "georgia", "playfair", "宋体", "楷", "明",
    ]) && !has(&["sans-serif", "sans "])
    {
        FALLBACK_SERIF
    } else {
        FALLBACK_SANS
    };
    // 降级链里已有的同名家族不重复写（`Songti SC` + 衬线链里也有 Songti SC）
    let have: Vec<String> = parts
        .iter()
        .map(|p| p.trim_matches(|c| c == '"' || c == '\'').trim().to_ascii_lowercase())
        .collect();
    for t in tail.split(',') {
        let t = t.trim();
        let bare = t.trim_matches(|c| c == '"' || c == '\'').trim().to_ascii_lowercase();
        if t.is_empty() || have.contains(&bare) {
            continue;
        }
        out.push_str(", ");
        out.push_str(t);
    }
    out
}

/// h1–h5 的默认排版（字体用主题的 `--font-heading`，颜色用 `--fg`/`--muted`）
pub fn builtin_headings() -> std::collections::BTreeMap<String, StyleMap> {
    let mut out = std::collections::BTreeMap::new();
    for (level, size, weight, lh, ls, color) in [
        ("h1", "56px", "800", "1.15", "-0.01em", "var(--fg)"),
        ("h2", "40px", "800", "1.2", "-0.005em", "var(--fg)"),
        ("h3", "30px", "700", "1.25", "0", "var(--fg)"),
        ("h4", "24px", "700", "1.3", "0", "var(--fg)"),
        ("h5", "20px", "600", "1.35", "0.01em", "var(--muted)"),
    ] {
        let mut m = StyleMap::new();
        m.insert("font-family".to_string(), "var(--font-heading)".to_string());
        m.insert("font-size".to_string(), size.to_string());
        m.insert("font-weight".to_string(), weight.to_string());
        m.insert("line-height".to_string(), lh.to_string());
        m.insert("letter-spacing".to_string(), ls.to_string());
        m.insert("color".to_string(), color.to_string());
        out.insert(level.to_string(), m);
    }
    out
}

/// 内置命名样式类（不写进 deck 也能引用）：`h1-grad` —— 主标题渐变色
///
/// 渐变的三个端点都走主题变量（`--fg → --accent → --violet`），所以换方案时颜色自动跟着变；
/// 科技蓝白那类「标题纯色」的方案用 `schemes.jbf-blue.styles["h1-grad"]` 把它覆盖成纯色。
/// deck 里同名的 `styles["h1-grad"]` / `scheme.styles["h1-grad"]` 继续覆盖这里的默认。
pub fn builtin_styles() -> std::collections::BTreeMap<String, StyleMap> {
    let mut out = std::collections::BTreeMap::new();
    let mut grad = StyleMap::new();
    grad.insert(
        "background".to_string(),
        "linear-gradient(90deg, var(--fg), var(--accent) 45%, var(--violet))".to_string(),
    );
    grad.insert("background-clip".to_string(), "text".to_string());
    grad.insert("color".to_string(), "transparent".to_string());
    out.insert("h1-grad".to_string(), grad);
    out
}

/// 类名是否“可用”：`deck.styles` 里定义过，或是内置的 `h1`–`h5` / `h1-grad`
pub fn class_exists(deck: &Deck, name: &str) -> bool {
    deck.styles.contains_key(name) || builtin_styles().contains_key(name) || HEADING_LEVELS.contains(&name)
}

pub const TRANSITION_TYPES: [&str; 4] = ["fade", "slide-y", "slide-x", "none"];

/// 元素点击行为
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// 点击聚焦自己（同页互斥；再点取消）
    Focus,
    /// 跳到另一页
    Goto { slide: String },
    /// 切换另一个元素的显隐（配合 foldable）
    Toggle { target: String },
}

/// 折叠开关：点它显示/隐藏 `targets`
/// 文本 ↔ Action（UI 编辑用）：`focus` / `goto s3` / `toggle s1-e9` / 空 = 无
pub fn parse_action(text: &str) -> Result<Option<Action>, String> {
    let t = text.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    let mut it = t.split_whitespace();
    let head = it.next().unwrap().to_ascii_lowercase();
    match head.as_str() {
        "focus" => Ok(Some(Action::Focus)),
        "goto" => match it.next() {
            Some(slide) => Ok(Some(Action::Goto { slide: slide.to_string() })),
            None => Err("goto 需要页 id，如 `goto s3`".into()),
        },
        "toggle" => match it.next() {
            Some(target) => Ok(Some(Action::Toggle { target: target.to_string() })),
            None => Err("toggle 需要元素 id，如 `toggle s1-e9`".into()),
        },
        other => Err(format!("未知点击行为 {other:?}（focus / goto / toggle）")),
    }
}

pub fn action_to_text(action: &Option<Action>) -> String {
    match action {
        None => String::new(),
        Some(Action::Focus) => "focus".into(),
        Some(Action::Goto { slide }) => format!("goto {slide}"),
        Some(Action::Toggle { target }) => format!("toggle {target}"),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Foldable {
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub expanded: bool,
    #[serde(default = "d_fold_more")]
    pub more: String,
    #[serde(default = "d_fold_less")]
    pub less: String,
}

fn d_fold_more() -> String {
    "展开更多 ▼".into()
}
fn d_fold_less() -> String {
    "收起 ▲".into()
}

/// 交互态样式（与 Element.style 同一份白名单）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct States {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub hover: StyleMap,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub active: StyleMap,
}

/// 交互态过渡：缺省 properties = hover/active 里出现过的键
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateTransition {
    #[serde(default = "d_st_duration")]
    pub duration: u32,
    #[serde(default = "d_st_easing")]
    pub easing: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
}

fn d_st_duration() -> u32 {
    200
}
fn d_st_easing() -> String {
    "ease".into()
}

impl Default for StateTransition {
    fn default() -> Self {
        Self {
            duration: d_st_duration(),
            easing: d_st_easing(),
            properties: Vec::new(),
        }
    }
}

/// 自动播放配置
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Autoplay {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, rename = "autoStart")]
    pub auto_start: bool,
    /// autoStart 的延迟秒数（默认 0.8，与参考实现一致：打开不立刻跳）
    #[serde(default = "d_ap_start_delay", rename = "autoStartDelay")]
    pub auto_start_delay: f32,
    /// 每个步骤停留秒数
    #[serde(default = "d_ap_duration", rename = "defaultDuration")]
    pub default_duration: f32,
    /// 步骤走完到翻页之间的停顿秒数
    #[serde(default = "d_ap_delay", rename = "slideDelay")]
    pub slide_delay: f32,
    /// 按 slide id 单独配置：focus / order / durations
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slides: std::collections::BTreeMap<String, SlideAutoplay>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SlideAutoplay {
    /// true = 该页所有步骤组轮流聚焦；数组 = 指定步号
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<FocusSpec>,
    /// 步号出场的自定义顺序（如 [2,1,3]）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<u32>,
    /// 与出场顺序一一对应的停留秒数
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub durations: Vec<f32>,
}

/// `"focus": true` 或 `"focus": [1, 3]`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FocusSpec {
    All(bool),
    Some(Vec<u32>),
}

fn d_ap_duration() -> f32 {
    2.0
}
fn d_ap_delay() -> f32 {
    1.5
}
fn d_ap_start_delay() -> f32 {
    0.8
}

impl Default for Autoplay {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_start: false,
            auto_start_delay: d_ap_start_delay(),
            default_duration: d_ap_duration(),
            slide_delay: d_ap_delay(),
            slides: std::collections::BTreeMap::new(),
        }
    }
}

/// 放映界面元素开关（导出壳 chrome）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chrome {
    #[serde(default = "yes")]
    pub progress: bool,
    #[serde(default = "yes")]
    pub dots: bool,
    #[serde(default = "yes")]
    pub counter: bool,
    #[serde(default = "yes")]
    pub nav: bool,
    #[serde(default = "yes")]
    pub outline: bool,
    #[serde(default = "yes")]
    pub hint: bool,
}

fn yes() -> bool {
    true
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

pub const STEP_MODES: [&str; 3] = ["none", "reveal", "focus"];
pub const STEP_EFFECTS: [&str; 3] = ["fade-up", "fade", "none"];

impl Default for Chrome {
    fn default() -> Self {
        Self {
            progress: true,
            dots: true,
            counter: true,
            nav: true,
            outline: true,
            hint: true,
        }
    }
}

pub const SLIDE_TYPES: [&str; 5] = ["cover", "section", "toc", "content", "thanks"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default = "default_w")]
    pub w: f32,
    #[serde(default = "default_h")]
    pub h: f32,
}

/// 一套「外观方案」：在基准主题之上覆盖颜色 / 字体 / 附加变量 / 命名样式。
/// 切换方式是给 `<html data-theme="<id>">` 换值（和 dark/light 同一套机制）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scheme {
    /// 界面/菜单里显示的名字（缺省用 id）
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// 只写要改的颜色键（缺省沿用基准主题）
    #[serde(default, skip_serializing_if = "SchemeColors::is_empty")]
    pub colors: SchemeColors,
    #[serde(default, skip_serializing_if = "SchemeFonts::is_empty")]
    pub fonts: SchemeFonts,
    /// 额外变量：名字（不带 `--`）→ 值
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub vars: std::collections::BTreeMap<String, String>,
    /// 命名样式覆盖：类名 → CSS 声明（`h1-grad` / `card` / `badge` …）
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub styles: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// 设计约束（设计原则 / 配色原则 / PPT 设计规范）；不参与渲染
    #[serde(default, skip_serializing_if = "DesignSpec::is_empty")]
    pub design: DesignSpec,
}

impl Default for Scheme {
    fn default() -> Self {
        Scheme {
            label: String::new(),
            colors: SchemeColors::default(),
            fonts: SchemeFonts::default(),
            vars: std::collections::BTreeMap::new(),
            styles: std::collections::BTreeMap::new(),
            design: DesignSpec::default(),
        }
    }
}

/// 主题的「设计约束」：设计原则 + 配色原则 + PPT 设计规范（只做数据/文档，不改渲染与校验）。
/// 数据来自 `src/assets/themes.all.json`，每套主题（base.dark / base.light / schemes.*）一份。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignSpec {
    /// 设计原则（一句话一条）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub principles: Vec<String>,
    /// 配色原则
    #[serde(default, skip_serializing_if = "DesignColor::is_empty")]
    pub color: DesignColor,
    /// PPT 设计规范
    #[serde(default, skip_serializing_if = "DesignRules::is_empty")]
    pub spec: DesignRules,
}

impl DesignSpec {
    pub fn is_empty(&self) -> bool {
        self.principles.is_empty() && self.color.is_empty() && self.spec.is_empty()
    }
}

/// 配色原则：总则 + 每个令牌的用途 + 面积上限 + 图表色板
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignColor {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub principles: Vec<String>,
    /// 令牌名（`bg`/`fg`/`accent`/`card`/…）→ 用途
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub usage: std::collections::BTreeMap<String, String>,
    /// 面积上限（百分比）：`{"accent": 10}` 表示强调色不超过画面 10%
    #[serde(default, rename = "areaMax", skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub area_max: std::collections::BTreeMap<String, f32>,
    /// 图表色板（按优先级，首色 = 主色）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chart: Vec<String>,
}

impl DesignColor {
    pub fn is_empty(&self) -> bool {
        self.principles.is_empty() && self.usage.is_empty() && self.area_max.is_empty() && self.chart.is_empty()
    }
}

/// 动效（主题档）：光源斜扫 + 文字渐变流动 + 呼吸；颜色一律写 `var(--x)`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignMotion {
    /// 这套主题是否默认开动效（缺省 true）；deck 级总开关是 `theme.motion`
    #[serde(default = "d_true")]
    pub enabled: bool,
    /// 缓动（`ease-in-out` / `linear` …）
    #[serde(default)]
    pub ease: String,
    /// 整页光源缓慢斜扫（落在 `.slide::before`，不碰元素）
    #[serde(default)]
    pub glow: Option<MotionGlow>,
    /// 文字渐变流动（内置类 `m-shimmer`）
    #[serde(default)]
    pub shimmer: Option<MotionCycle>,
    /// 呼吸（内置类 `m-breathe`）
    #[serde(default)]
    pub breathe: Option<MotionBreathe>,
    /// 启用的闸门（文档化）：prefers-reduced-motion / print / offSlide / editing
    #[serde(default)]
    pub gates: Vec<String>,
}

impl Default for DesignMotion {
    fn default() -> Self {
        Self { enabled: true, ease: "ease-in-out".into(), glow: None, shimmer: None, breathe: None, gates: Vec::new() }
    }
}

/// 光源斜扫：`from(x%,y%) → to(x%,y%)` 是相对光斑自身大小的位移
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionGlow {
    /// 光影落在哪：`text`（默认，只让**文字**颜色被光带扫过）| `background`（整页背景光斑）
    #[serde(default)]
    pub target: String,
    /// 兜底时长（秒）：封面标题宽度未知时用；有宽度时按 `speed` 算（宽度 / 速度）
    pub dur: f32,
    /// 光带速度（px/秒，按封面标题框宽计）→ `dur = 宽度 / speed`（越宽越慢，速度不变）
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default, rename = "fromX")]
    pub from_x: f32,
    #[serde(default, rename = "fromY")]
    pub from_y: f32,
    #[serde(default, rename = "toX")]
    pub to_x: f32,
    #[serde(default, rename = "toY")]
    pub to_y: f32,
    /// 光斑模糊半径（px）
    #[serde(default)]
    pub blur: f32,
    /// 光斑不透明度（0–1）
    #[serde(default)]
    pub opacity: f32,
    /// 光斑颜色：必须写 `var(--x)`
    #[serde(default)]
    pub color: String,
}

/// 周期动画（shimmer）：`dur` 秒一轮；`size` 是 `background-size` 横向百分比（0 = 关掉）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionCycle {
    pub dur: f32,
    #[serde(default)]
    pub size: Option<f32>,
}

/// 呼吸动画：`opacity` 在 `min` 与 1 之间往返
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionBreathe {
    pub dur: f32,
    #[serde(default)]
    pub min: Option<f32>,
}

/// PPT 设计规范：画布 / 字号梯度 / 圆角 / 阴影 / 间距 / 禁用项
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignRules {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub canvas: String,
    /// 标题规范（style/weight/h1/h2/h3/letterSpacing）
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub title: std::collections::BTreeMap<String, serde_json::Value>,
    /// 正文规范（size/lineHeight/maxCharsPerLine）
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub body: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub radius: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shadow: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub spacing: std::collections::BTreeMap<String, String>,
    /// 禁用项（硬约束，写给人/模型看）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub avoid: Vec<String>,
    /// 首页（封面）/ 尾页规范：`slides_from_markdown` 转换 Markdown 概要时按它排版
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<DesignPages>,
    /// 动效（光源斜扫 / 文字渐变流动 / 呼吸）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<DesignMotion>,
}

/// 首页 / 尾页两套版式规范
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignPages {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<PageSpec>,
    /// 章节页（`## 章节名`）：大号序号 + 标题 + tag
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<PageSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<PageSpec>,
}

/// 一页的版式规范（封面用到 badge / title / lead / tag，尾页用到 title / sub）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PageSpec {
    /// 主标题样式：`grad`（挂 `h1-grad` 渐变类）| `solid`（纯色）
    #[serde(default, rename = "titleStyle")]
    pub title_style: String,
    /// 左右页边距（px）
    #[serde(default)]
    pub margin: Option<f32>,
    /// 首个元素的 y（px）
    #[serde(default)]
    pub top: Option<f32>,
    #[serde(default)]
    pub badge: Option<TextSpec>,
    /// 章节页的大号序号（`01` / `02` …）
    #[serde(default)]
    pub num: Option<TextSpec>,
    #[serde(default)]
    pub title: Option<TextSpec>,
    #[serde(default)]
    pub lead: Option<TextSpec>,
    #[serde(default)]
    pub tag: Option<TextSpec>,
    #[serde(default)]
    pub sub: Option<TextSpec>,
}

/// 一个文本元素的规范（缺省值见 `slides_from_markdown` 里的兜底）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TextSpec {
    #[serde(default)]
    pub size: Option<f32>,
    /// 标题超长时降到这个字号
    #[serde(default, rename = "minSize")]
    pub min_size: Option<f32>,
    #[serde(default)]
    pub weight: Option<u32>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub align: Option<String>,
    /// 元素高度（px）
    #[serde(default)]
    pub h: Option<f32>,
    /// 相对上一个元素的垂直间距（px）
    #[serde(default)]
    pub gap: Option<f32>,
    /// 固定文字（尾页缺省副标用，如「感谢观看」）
    #[serde(default)]
    pub text: Option<String>,
    /// 最多几个（封面 tag 行）
    #[serde(default)]
    pub max: Option<usize>,
}

impl DesignRules {
    pub fn is_empty(&self) -> bool {
        self.canvas.is_empty()
            && self.title.is_empty()
            && self.body.is_empty()
            && self.radius.is_empty()
            && self.shadow.is_empty()
            && self.spacing.is_empty()
            && self.avoid.is_empty()
            && self.pages.is_none()
            && self.motion.is_none()
    }
}

/// 方案里的颜色覆盖（每个键可选 → 缺省继承基准）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SchemeColors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
}

impl SchemeColors {
    pub fn is_empty(&self) -> bool {
        self.bg.is_none() && self.fg.is_none() && self.accent.is_none() && self.muted.is_none()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SchemeFonts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

impl SchemeFonts {
    pub fn is_empty(&self) -> bool {
        self.heading.is_none() && self.body.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    #[serde(default)]
    pub colors: Colors,
    #[serde(default)]
    pub fonts: Fonts,
    /// 明亮主题覆盖（只写要改的键；缺省沿用 dark 值）。按 `T` 键或 `data-theme="light"` 生效
    #[serde(default, skip_serializing_if = "LightColors::is_empty")]
    pub light: LightColors,
    /// **动效总开关（默认开）**：`false` → 导出件不发动效 CSS（`.slide::before` 光斑、`m-*` 类全没有）
    #[serde(default = "d_true")]
    pub motion: bool,
    /// 额外主题变量：名字（不带 `--`）→ 值，输出成 `--名字: 值;`
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub vars: std::collections::BTreeMap<String, String>,
    /// 初始主题：dark（默认）| light
    #[serde(default = "d_theme_mode")]
    pub mode: String,
    /// 用 localStorage 记住用户切过的主题（默认 true；关掉则每次打开都回到 mode）
    #[serde(default = "yes")]
    pub remember: bool,
    /// 外观方案（`mode` 可以指向其中任意一个 id）。`dark` / `light` 是内置方案。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub schemes: std::collections::BTreeMap<String, Scheme>,
    /// 标题默认排版（键 `h1`–`h5`；只写要改的键/属性，缺省用 `builtin_headings()`）
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub headings: std::collections::BTreeMap<String, StyleMap>,
}

fn d_true() -> bool {
    true
}

fn d_theme_mode() -> String {
    "dark".into()
}

/// 明亮主题的颜色覆盖（partial）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LightColors {
    /// 明亮主题下额外主题变量的覆盖
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub vars: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
}

impl LightColors {
    pub fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.fg.is_none()
            && self.accent.is_none()
            && self.muted.is_none()
            && self.vars.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Colors {
    #[serde(default = "c_bg")]
    pub bg: String,
    #[serde(default = "c_fg")]
    pub fg: String,
    #[serde(default = "c_accent")]
    pub accent: String,
    #[serde(default = "c_muted")]
    pub muted: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fonts {
    #[serde(default = "f_sans")]
    pub heading: String,
    #[serde(default = "f_sans")]
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub id: String,
    #[serde(default = "default_layout")]
    pub layout: String,
    /// 渲染语义页型：cover | section | toc | content | thanks（空 = 由 layout 推导）
    #[serde(default, rename = "type")]
    pub kind: String,
    /// 大纲 / 目录用的标题（空 = 取第一个文本元素首行）
    #[serde(default)]
    pub name: String,
    /// 步骤模式：空/none | reveal（逐个出现）| focus（全部在场再轮流高亮）
    #[serde(default, rename = "stepMode")]
    pub step_mode: String,
    /// 有“当前步/聚焦项”时把其余元素淡化到 .34
    #[serde(default)]
    pub spotlight: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub elements: Vec<Element>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: String,
    pub frame: Frame,
    pub props: Props,
    /// 元素级 CSS 声明：属性名 → CSS 值（`border: 1px solid #38bdf8`）。
    /// 渲染时排在 typed props 之后，所以能覆盖 `fill` / `radius` / `color` / `align`。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub style: StyleMap,
    /// 第 N 步出现（1 起；0 = 一开始就在）
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step: u32,
    /// 属于“卡片/指标”类：focus 模式下的高亮候选
    #[serde(default, skip_serializing_if = "is_false")]
    pub focusable: bool,
    /// 出现效果：空/fade-up | fade | none
    #[serde(default, skip_serializing_if = "String::is_empty", rename = "stepEffect")]
    pub step_effect: String,
    /// 点击行为（S5）：focus | goto{slide} | toggle{target}
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    /// 聚焦分组：同一组的元素一起高亮 / 一起淡化（扁平模型里“一张卡片 = 底+文字”就靠它）
    #[serde(default, skip_serializing_if = "String::is_empty", rename = "focusGroup")]
    pub focus_group: String,
    /// hover 分组：同一组的元素一起进入 hover 态（悬停任一成员，全组套用自己的 `states.hover`）
    /// —— 扁平模型里“鼠标落在卡片的文字上，整张卡片也要亮”就靠它
    #[serde(default, skip_serializing_if = "String::is_empty", rename = "hoverGroup")]
    pub hover_group: String,
    /// 折叠开关（S5）：点它显示/隐藏 `targets`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foldable: Option<Foldable>,
    /// 交互态样式（S5）：hover / active 的 CSS 声明
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub states: Option<States>,
    /// 交互态过渡（S5）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<StateTransition>,
    /// 引用的命名样式名（有序；实际权重见 render 的规则顺序说明）
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
}

/// CSS 属性名 → CSS 值。用 BTreeMap 保证序列化稳定（同一份样式永远同样的 JSON 顺序）。
pub type StyleMap = std::collections::BTreeMap<String, String>;

/// 允许写进 `style` 的 CSS 属性白名单（属性名与 CSS 完全一致，小写）。
/// 不含几何/层级类属性 —— 它们由 `frame` 与 `elements` 数组顺序单独控制，避免双真相。
pub const STYLE_WHITELIST: &[&str] = &[
    // 背景
    "background", "background-color", "background-image", "background-size",
    "background-position", "background-repeat", "background-clip", "background-blend-mode",
    // 边框 / 轮廓
    "border", "border-width", "border-style", "border-color", "border-radius",
    "border-top", "border-right", "border-bottom", "border-left",
    "border-top-left-radius", "border-top-right-radius",
    "border-bottom-left-radius", "border-bottom-right-radius",
    "outline", "outline-width", "outline-style", "outline-color", "outline-offset",
    // 内外边距
    "padding", "padding-top", "padding-right", "padding-bottom", "padding-left",
    "margin", "margin-top", "margin-right", "margin-bottom", "margin-left",
    // 布局（容器内）
    "display", "flex-direction", "flex-wrap", "flex-grow", "flex-shrink", "order",
    "align-items", "align-content", "align-self", "justify-content", "justify-items",
    "gap", "row-gap", "column-gap", "grid-template-columns", "grid-template-rows",
    // 文字
    "font-family", "font-size", "font-weight", "font-style", "font-variant",
    "color", "letter-spacing", "line-height", "text-align", "text-decoration", "text-transform",
    "text-indent", "text-shadow", "white-space", "word-break", "overflow-wrap",
    // 盒子 / 效果
    "opacity", "box-shadow", "overflow", "overflow-x", "overflow-y", "box-sizing",
    "aspect-ratio", "mix-blend-mode", "filter", "backdrop-filter", "clip-path", "isolation",
    // 命中测试：none 让鼠标“穿透”到下面的元素（文字不挡卡片 hover 就用它）
    "pointer-events",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rot: f32,
}

/// 元素类型就是 props 的 tag：`{"type":"text", ...}` / `{"type":"shape", ...}`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Props {
    Text {
        text: String,
        size: f32,
        weight: u32,
        color: String,
        align: String,
    },
    Shape {
        fill: String,
        radius: f32,
    },
    /// 表格（S7）：首行可作表头；单元格是纯文本
    Table {
        #[serde(default)]
        header: Vec<String>,
        #[serde(default)]
        rows: Vec<Vec<String>>,
        #[serde(default = "d_tbl_size")]
        size: f32,
        /// 是否斑马纹
        #[serde(default)]
        stripe: bool,
    },
    /// 图片元素：`src` 只能是 `asset:<hash>`（查 `Deck.assets`）或 `data:image/…;base64,…`。
    /// 渲染成 `<div class="el el-image"><img …></div>`，几何仍由 `frame` 控制。
    Image {
        src: String,
        /// 无障碍文本，也是图片缺失时占位框的说明
        #[serde(default)]
        alt: String,
        /// `object-fit`：contain（适应，默认）/ cover（填充）/ fill（拉伸）
        #[serde(default = "d_img_fit")]
        fit: String,
        /// 圆角 px（与 `Shape.radius` 同名同义；`style.border-radius` 可覆盖）
        #[serde(default)]
        radius: f32,
        /// `object-position`（cover 时的取景窗口），默认居中
        #[serde(default = "d_img_pos")]
        pos: String,
        /// 原始像素 `[w,h]`（可缺失）：只用于「还原比例 / 等比计算」，不参与布局
        #[serde(default)]
        nat: Vec<f32>,
    },
}

fn d_tbl_size() -> f32 {
    15.0
}

fn d_img_fit() -> String {
    "contain".into()
}

fn d_img_pos() -> String {
    "50% 50%".into()
}

// ───────────────────────── 图片元素的限额与白名单 ─────────────────────────

/// `object-fit` 可选值
pub const IMG_FITS: &[&str] = &["contain", "cover", "fill"];

/// 允许的图片 mime（写进 data URI 的那个子类型；与 `img_ext` 一一对应）
pub const IMG_MIMES: &[&str] = &["png", "jpeg", "gif", "svg+xml", "webp", "avif", "bmp"];

/// 允许的图片扩展名（嗅探结果用的扩展名）
pub const IMG_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp", "avif", "bmp"];

/// 单张图片原始字节上限（Q4：5 MB）
pub const IMG_MAX_BYTES: u64 = 5 * 1024 * 1024;

/// 单条 data URI 字符上限（5MB × 1.333 + 前缀 ≈ 7MB，留余量到 8MB）
pub const IMG_MAX_INLINE_CHARS: usize = 8_000_000;

/// 单页图片内联字节预算（Q4：12 MB）—— 超过就渲染占位框 + 警告
pub const IMG_PAGE_BUDGET: usize = 12_000_000;

/// `Deck.assets` 条目数上限
pub const IMG_MAX_ASSETS: usize = 64;

// ───────────────────────────── 默认值 ─────────────────────────────

/// 工程文件格式版本：与 `docs/deck.schema.json` 的根级 `"version"` 保持一致
pub const DECK_VERSION: &str = "0.1.0";

fn default_version() -> String {
    DECK_VERSION.to_string()
}

/// 反序列化兼容旧文件：`"version": 1`（整数，老格式）也收下，等价于当前版本。
fn de_version<'de, D>(de: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let v = serde_json::Value::deserialize(de)?;
    Ok(match v {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => {
            // 老文件写的是整数格式号；1 对应这次改成字符串之前的唯一版本
            if n.as_i64() == Some(1) {
                DECK_VERSION.to_string()
            } else {
                n.to_string()
            }
        }
        _ => DECK_VERSION.to_string(),
    })
}
fn default_title() -> String {
    "未命名演示".into()
}
fn default_w() -> f32 {
    CANVAS_W
}
fn default_h() -> f32 {
    CANVAS_H
}
fn default_layout() -> String {
    "content".into()
}
/// 主题默认色的取值源头是 `src/assets/themes.all.json` 的 `base.dark.colors`
/// （`Colors` 的 serde 默认值 = 这份基准盘；deck 的 `theme.colors` 写了自己的值就赢）
fn c_bg() -> String {
    themes().base.dark.colors.bg.clone()
}
fn c_fg() -> String {
    themes().base.dark.colors.fg.clone()
}
fn c_accent() -> String {
    themes().base.dark.colors.accent.clone()
}
fn c_muted() -> String {
    themes().base.dark.colors.muted.clone()
}
fn f_sans() -> String {
    // 默认字体直接用富兜底栈（Apple + Windows + 中文），新工程开箱就有降级能力
    FALLBACK_SANS.into()
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            version: DECK_VERSION.to_string(),
            meta: Meta::default(),
            theme: Theme::default(),
            css: String::new(),
            js: String::new(),
            styles: std::collections::BTreeMap::new(),
            chrome: Chrome::default(),
            transition: Transition::default(),
            autoplay: Autoplay::default(),
            outline: String::new(),
            assets: std::collections::BTreeMap::new(),
            slides: Vec::new(),
        }
    }
}
impl Default for Meta {
    fn default() -> Self {
        Self {
            title: default_title(),
            w: CANVAS_W,
            h: CANVAS_H,
        }
    }
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            colors: Colors::default(),
            fonts: Fonts::default(),
            light: LightColors::default(),
            motion: true,
            vars: std::collections::BTreeMap::new(),
            mode: d_theme_mode(),
            remember: true,
            schemes: std::collections::BTreeMap::new(),
            headings: std::collections::BTreeMap::new(),
        }
    }
}

/// 主题颜色 key（4 个基准色，输出成 `--bg/--fg/--accent/--muted`）。
/// 代码里先定死 key 清单：`themes.all.json` 的 `base.dark` / `base.light` 必须给全这一组。
pub const THEME_COLOR_KEYS: [&str; 4] = ["bg", "fg", "accent", "muted"];

/// 主题变量 key（输出成 `--card/--line/--hl-bg/--hl-line/--scrim/--violet`）。
/// 同样是 `base.dark` / `base.light` 必须给全的一组；方案（`schemes.*`）可以再加自己的键。
pub const THEME_VAR_KEYS: [&str; 6] = ["card", "line", "hl-bg", "hl-line", "scrim", "violet"];

/// `base.*.colors` 的严格版：4 个键都是必填（不套 serde 默认值，
/// 否则 `Colors` 的默认值又要回来读 `themes()` → 解析期递归）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseColors {
    pub bg: String,
    pub fg: String,
    pub accent: String,
    pub muted: String,
}

/// 一套基准盘（`dark` / `light`）：4 个颜色 + 6 个变量
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasePalette {
    #[serde(default)]
    pub label: String,
    pub colors: BaseColors,
    #[serde(default)]
    pub vars: std::collections::BTreeMap<String, String>,
    /// 设计约束（与 `schemes.*` 同一套结构）
    #[serde(default)]
    pub design: DesignSpec,
}

impl BasePalette {
    fn colors(&self) -> Colors {
        Colors {
            bg: self.colors.bg.clone(),
            fg: self.colors.fg.clone(),
            accent: self.colors.accent.clone(),
            muted: self.colors.muted.clone(),
        }
    }
}

/// `src/assets/themes.all.json` 的解析结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Themes {
    pub base: BaseThemes,
    #[serde(default)]
    pub schemes: std::collections::BTreeMap<String, Scheme>,
}

/// `base` 节：`dark` = `:root` 的默认盘，`light` = `html[data-theme="light"]` 的默认盘
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseThemes {
    pub dark: BasePalette,
    pub light: BasePalette,
}

/// 内置主题数据（`src/assets/themes.all.json`，编译期 `include_str!` 嵌入，改完需重新构建）。
///
/// 文件结构：`base.dark` / `base.light` 各是一套「4 颜色 + 6 变量」的完整盘，
/// `schemes` 是额外方案（`jbf-blue` / `jbf-dark`，只写要覆盖的键）。
/// deck 里的 `theme.colors` / `theme.light` / `theme.vars` / `theme.schemes` 永远优先。
pub fn themes() -> &'static Themes {
    const THEMES_JSON: &str = include_str!("../assets/themes.all.json");
    static CACHE: std::sync::OnceLock<Themes> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        serde_json::from_str::<Themes>(THEMES_JSON)
            .expect("src/assets/themes.all.json 解析失败（内置主题数据文件写坏了）")
    })
}

/// 内置方案表（`dark` / `light` 另算：它们由 `base` + deck 的 theme 派生，见 `Deck::scheme`）
pub fn builtin_schemes() -> std::collections::BTreeMap<String, Scheme> {
    themes().schemes.clone()
}
impl Colors {
    /// 按 `THEME_COLOR_KEYS` 里的键名取可变槽位（键名之外返回 None）
    fn slot_mut(&mut self, key: &str) -> Option<&mut String> {
        match key {
            "bg" => Some(&mut self.bg),
            "fg" => Some(&mut self.fg),
            "accent" => Some(&mut self.accent),
            "muted" => Some(&mut self.muted),
            _ => None,
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            bg: c_bg(),
            fg: c_fg(),
            accent: c_accent(),
            muted: c_muted(),
        }
    }
}
impl Default for Fonts {
    fn default() -> Self {
        Self {
            heading: f_sans(),
            body: f_sans(),
        }
    }
}

// ───────────────────────────── 版式 ─────────────────────────────

pub const LAYOUTS: [(&str, &str); 3] = [
    ("title", "标题页"),
    ("content", "内容页"),
    ("closing", "结束页"),
];

/// 按版式生成一页。返回的 slide 有规范 id 的标题 + 正文两个文本元素（nth 0 / 1）。
pub fn make_slide(layout: &str, id: &str, title: &str, body: &str) -> Slide {
    // 默认标题级别：封面/结束页 = h1，内容页 = h2
    let level = match layout {
        "title" | "closing" => "h1",
        _ => "h2",
    };
    make_slide_n(layout, id, title, body, level)
}

/// 同 `make_slide`，但显式指定标题元素的标题级别类（`h1`–`h5`；空串 = 不加类）。
///
/// 正文元素不挂标题类（它就是普通文本）；标题类决定 `.c-hN`（字体/字号/权重/颜色）从主题里取。
pub fn make_slide_n(layout: &str, id: &str, title: &str, body: &str, heading: &str) -> Slide {
    let heading_classes: Vec<String> = if heading.is_empty() {
        Vec::new()
    } else {
        vec![heading.to_string()]
    };
    let text = |n: usize, s: &str, frame: Frame, size: f32, weight: u32, color: &str, align: &str| Element {
        id: format!("{id}-e{n}"),
        frame,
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
        props: Props::Text {
            text: s.to_string(),
            size,
            weight,
            color: color.to_string(),
            align: align.to_string(),
        },
    };
    let frame = |x: f32, y: f32, w: f32, h: f32| Frame { x, y, w, h, rot: 0.0 };

    let (elements, id_offset) = match layout {
        "title" => (
            vec![
                Element {
                    id: format!("{id}-e0"),
                    frame: frame(96.0, 196.0, 120.0, 8.0),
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
                    props: Props::Shape {
                        fill: "var(--accent)".into(),
                        radius: 4.0,
                    },
                },
                Element {
                    classes: heading_classes.clone(),
                    ..text(1, title, frame(96.0, 240.0, 800.0, 120.0), 64.0, 700, "var(--fg)", "left")
                },
                text(2, body, frame(96.0, 392.0, 800.0, 80.0), 26.0, 400, "var(--muted)", "left"),
            ],
            3,
        ),
        "closing" => (
            vec![
                Element {
                    classes: heading_classes.clone(),
                    ..text(1, title, frame(96.0, 300.0, 1088.0, 140.0), 56.0, 700, "var(--fg)", "center")
                },
                text(2, body, frame(96.0, 456.0, 1088.0, 60.0), 24.0, 400, "var(--muted)", "center"),
            ],
            3,
        ),
        // content（默认）
        _ => (
            vec![
                Element {
                    classes: heading_classes.clone(),
                    ..text(1, title, frame(96.0, 72.0, 1088.0, 84.0), 40.0, 700, "var(--fg)", "left")
                },
                text(2, body, frame(96.0, 196.0, 1088.0, 420.0), 26.0, 400, "var(--fg)", "left"),
            ],
            3,
        ),
    };
    let _ = id_offset;
    Slide {
        id: id.to_string(),
        layout: layout.to_string(),
        kind: match layout {
            "title" => "cover".to_string(),
            "closing" => "thanks".to_string(),
            _ => "content".to_string(),
        },
        name: String::new(),
        step_mode: String::new(),
        spotlight: false,
        notes: String::new(),
        elements,
    }
}

/// 新建一篇演示：3 页（标题 / 内容 / 结束）
pub fn new_deck() -> Deck {
    Deck {
        slides: vec![
            make_slide("title", "s1", "Html PPT IDE", "拖动排版，写代码，导出单文件 HTML"),
            make_slide("content", "s2", "第二页", "在这里写要点：\n· 第一条\n· 第二条"),
            make_slide("closing", "s3", "谢谢", "欢迎提问"),
        ],
        ..Default::default()
    }
}

// ───────────────────────────── 访问与修改 ─────────────────────────────

impl Slide {
    /// 文本元素按字号从大到小（同字号按文档顺序）排 → 元素下标。
    /// 用来认“标题 / 正文”，因为导入或还原来的 deck 里第一个文本可能是 kicker。
    fn text_indices_by_size(&self) -> Vec<usize> {
        let mut idx: Vec<(usize, f32)> = self
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match &e.props {
                Props::Text { size, .. } => Some((i, *size)),
                _ => None,
            })
            .collect();
        idx.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
        idx.into_iter().map(|(i, _)| i).collect()
    }

    /// 第 which 个“被编辑的文本”（0=标题=最大字号，1=正文=次大字号）
    pub fn text_for_edit(&self, which: usize) -> &str {
        match self.text_indices_by_size().get(which) {
            Some(&i) => match &self.elements[i].props {
                Props::Text { text, .. } => text,
                _ => "",
            },
            None => "",
        }
    }

    pub fn set_text_for_edit(&mut self, which: usize, value: String) {
        if let Some(&i) = self.text_indices_by_size().get(which) {
            if let Props::Text { text, .. } = &mut self.elements[i].props {
                *text = value;
            }
        }
    }

    /// 生效的页型：显式 `type` 优先，否则由 layout 推导
    pub fn eff_type(&self) -> &str {
        if !self.kind.trim().is_empty() {
            return self.kind.trim();
        }
        match self.layout.as_str() {
            "title" => "cover",
            "closing" => "thanks",
            _ => "content",
        }
    }

    /// 生效的大纲标题：`name` 优先，否则取第一个文本元素首行，再否则用 id
    pub fn eff_name(&self) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_string();
        }
        let first = self.text_for_edit(0).lines().next().unwrap_or("").trim();
        if first.is_empty() {
            self.id.clone()
        } else {
            first.to_string()
        }
    }

    /// 第 nth 个文本元素（nth=0 标题，nth=1 正文）
    pub fn text_nth(&self, nth: usize) -> &str {
        self.elements
            .iter()
            .filter_map(|e| match &e.props {
                Props::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .nth(nth)
            .unwrap_or("")
    }


    /// 换版式：保留标题 / 正文 / 备注，重建元素
    pub fn relayout(&mut self, layout: &str) {
        let title = self.text_for_edit(0).to_string();
        let body = self.text_for_edit(1).to_string();
        let fresh = make_slide(layout, &self.id, &title, &body);
        self.layout = fresh.layout;
        self.kind = fresh.kind;
        self.elements = fresh.elements;
    }

    /// 新元素的唯一 id（`{slide}-x{n}`）
    pub fn next_element_id(&self) -> String {
        let mut n = self.elements.len();
        loop {
            let id = format!("{}-x{n}", self.id);
            if !self.elements.iter().any(|e| e.id == id) {
                return id;
            }
            n += 1;
        }
    }

    /// 新增文本元素（逐次错开，避免完全重叠）
    pub fn add_text(&mut self) -> String {
        let id = self.next_element_id();
        let k = self.elements.len() as f32;
        self.elements.push(Element {
            id: id.clone(),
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
            frame: Frame {
                x: 140.0 + (k % 5.0) * 28.0,
                y: 300.0 + (k % 7.0) * 24.0,
                w: 420.0,
                h: 56.0,
                rot: 0.0,
            },
            props: Props::Text {
                text: "新文本".into(),
                size: 28.0,
                weight: 400,
                color: "var(--fg)".into(),
                align: "left".into(),
            },
        });
        id
    }

    /// 新增矩形元素
    pub fn add_shape(&mut self) -> String {
        let id = self.next_element_id();
        let k = self.elements.len() as f32;
        self.elements.push(Element {
            id: id.clone(),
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
            frame: Frame {
                x: 240.0 + (k % 5.0) * 28.0,
                y: 360.0 + (k % 7.0) * 24.0,
                w: 220.0,
                h: 120.0,
                rot: 0.0,
            },
            props: Props::Shape {
                fill: "var(--accent)".into(),
                radius: 12.0,
            },
        });
        id
    }

    /// 新增图片元素：`src` 为 `asset:<hash>`（或 `data:`），`nat` 为原始像素（可空）。
    ///
    /// 初始框由 [`image_default_frame`] 算：等比、不超画布 60%、居中、小图不放大。
    pub fn add_image(&mut self, src: String, alt: String, nat: Vec<f32>, w: f32, h: f32) -> String {
        let id = self.next_element_id();
        self.elements.push(Element {
            id: id.clone(),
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
            frame: image_default_frame(&nat, w, h),
            props: Props::Image {
                src,
                alt,
                fit: d_img_fit(),
                radius: 0.0,
                pos: d_img_pos(),
                nat,
            },
        });
        id
    }

    /// 新增表格元素（2 列 × 2 行，首行作表头；错开摆放）
    pub fn add_table(&mut self) -> String {
        let id = self.next_element_id();
        let k = self.elements.len() as f32;
        self.elements.push(Element {
            id: id.clone(),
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
            frame: Frame {
                x: 140.0 + (k % 5.0) * 28.0,
                y: 300.0 + (k % 7.0) * 24.0,
                w: 560.0,
                h: 180.0,
                rot: 0.0,
            },
            props: Props::Table {
                header: vec!["列 1".into(), "列 2".into()],
                rows: vec![vec!["内容".into(), "内容".into()]],
                size: 15.0,
                stripe: true,
            },
        });
        id
    }

    /// 侧栏里显示的短标题：优先 `name`（大纲标题），否则取第一个文本元素首行
    /// 侧栏/目录用的单行标题：最多 `max` 个字，超出的用 `…` 顶掉最后一个字
    /// （总数仍然 ≤ max，例如 max=10 → 9 个字 + `…`）
    pub fn short_title_max(&self, max: usize) -> String {
        let raw = if !self.name.trim().is_empty() {
            self.name.trim().to_string()
        } else {
            let t = self.text_nth(0);
            let t = t.lines().next().unwrap_or("").trim().to_string();
            if t.is_empty() {
                "(无标题)".to_string()
            } else {
                t
            }
        };
        let n = raw.chars().count();
        if n <= max || max == 0 {
            raw
        } else {
            format!("{}…", raw.chars().take(max - 1).collect::<String>())
        }
    }
}

impl Deck {
    /// 全部可选方案：内置 `dark` / `light` + `jbf-blue` / `jbf-dark` + deck 自定义（同名以 deck 覆盖）
    /// 返回 (id, 标签, 是否可删) —— `dark`/`light` 不可删
    pub fn scheme_list(&self) -> Vec<(String, String, bool)> {
        let lbl = |raw: &str, fallback: &str| if raw.is_empty() { fallback.to_string() } else { raw.to_string() };
        let mut out: Vec<(String, String, bool)> = vec![
            ("dark".into(), lbl(&themes().base.dark.label, "dark"), false),
            ("light".into(), lbl(&themes().base.light.label, "light"), false),
        ];
        for (id, sch) in builtin_schemes() {
            let label = if sch.label.is_empty() { id.clone() } else { sch.label.clone() };
            out.push((id, label, false));
        }
        for (id, sch) in &self.theme.schemes {
            let label = if sch.label.is_empty() { id.clone() } else { sch.label.clone() };
            let builtin = id == "dark" || id == "light";
            if let Some(slot) = out.iter_mut().find(|(i, _, _)| i == id) {
                slot.1 = label;
            } else {
                out.push((id.clone(), label, !builtin));
            }
        }
        out
    }

    /// 取某个方案的定义（先查 deck 自定义，再查内置方案，最后是 `dark` / `light`）。
    ///
    /// `dark` = `base.dark` + deck 的 `theme.colors` / `theme.vars` 覆盖；
    /// `light` = `base.light` + deck 的 `theme.light`（逐键） / `theme.vars` 覆盖。
    /// 两者返回的都是**完整盘**（4 颜色 + 6 变量），不是空覆盖。
    pub fn scheme(&self, id: &str) -> Option<Scheme> {
        // 除 dark/light 外：deck 自定义 → 内置方案表，就这两条路
        if id != "dark" && id != "light" {
            if let Some(s) = self.theme.schemes.get(id) {
                return Some(s.clone());
            }
            return builtin_schemes().get(id).cloned();
        }
        // dark/light：颜色与变量永远由 `base.*` + `theme.colors`/`theme.light`/`theme.vars` 解析，
        // deck 里同名的 `theme.schemes[id]` 只当「方案级样式覆盖」叠加层（colors/vars 不认，避免串味）
        let overlay = self.theme.schemes.get(id);
        let base = match id {
            "dark" => &themes().base.dark,
            _ => &themes().base.light,
        };
        // 先铺 base 盘，再让 deck 的覆盖逐键压上去
        let mut colors = base.colors();
        let mut vars = base.vars.clone();
        for (k, v) in &self.theme.vars {
            vars.insert(k.clone(), v.clone());
        }
        if id == "light" {
            // 亮色：deck 的 theme.light 逐键覆盖（theme.colors 是暗色盘，不参与）
            let l = &self.theme.light;
            for k in THEME_COLOR_KEYS {
                let src = match k {
                    "bg" => l.bg.clone(),
                    "fg" => l.fg.clone(),
                    "accent" => l.accent.clone(),
                    _ => l.muted.clone(),
                };
                if let (Some(v), Some(slot)) = (src, colors.slot_mut(k)) {
                    *slot = v;
                }
            }
            for (k, v) in &l.vars {
                vars.insert(k.clone(), v.clone());
            }
        } else {
            // 暗色：就是 deck 的 theme.colors（它自己的默认值来自 base.dark.colors）
            colors = self.theme.colors.clone();
        }
        let label = overlay
            .map(|o| o.label.clone())
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| if base.label.is_empty() { id.to_string() } else { base.label.clone() });
        Some(Scheme {
            label,
            design: base.design.clone(),
            colors: SchemeColors {
                bg: Some(colors.bg),
                fg: Some(colors.fg),
                accent: Some(colors.accent),
                muted: Some(colors.muted),
            },
            vars,
            styles: overlay.map(|o| o.styles.clone()).unwrap_or_default(),
            fonts: SchemeFonts::default(),
        })
    }

    /// 某方案该不该播动效：`theme.motion`（deck 总开关）&& 主题的 `design.motion.enabled`
    pub fn motion_on(&self, scheme_id: &str) -> bool {
        if !self.theme.motion {
            return false;
        }
        self.scheme(scheme_id)
            .map(|s| s.design.spec.motion.map(|m| m.enabled).unwrap_or(true))
            .unwrap_or(true)
    }

    /// 方案 id 是否可用
    pub fn scheme_exists(&self, id: &str) -> bool {
        self.scheme(id).is_some()
    }

    /// 当前默认方案（`theme.mode`）
    pub fn default_scheme(&self) -> String {
        let m = self.theme.mode.trim();
        if m.is_empty() || !self.scheme_exists(m) {
            "dark".to_string()
        } else {
            m.to_string()
        }
    }

    /// 取出方案的可写引用：deck 里没有就从内置/基准克隆一份进来（编辑内置方案时自动落盘）
    pub fn ensure_scheme_mut(&mut self, id: &str) -> Option<&mut Scheme> {
        if !self.theme.schemes.contains_key(id) {
            let mut base = self.scheme(id)?;
            // 设计约束（principles/color/spec）是主题元数据：留在 themes.all.json，不进 deck 文件
            base.design = DesignSpec::default();
            self.theme.schemes.insert(id.to_string(), base);
        }
        self.theme.schemes.get_mut(id)
    }

    /// 某个标题级别的最终排版：内置默认 + `theme.headings[level]` 覆盖（逐属性合并）
    pub fn heading_style(&self, level: &str) -> StyleMap {
        let mut out = builtin_headings().remove(level).unwrap_or_default();
        if let Some(over) = self.theme.headings.get(level) {
            for (k, v) in over {
                out.insert(k.clone(), v.clone());
            }
        }
        out
    }

    /// 把某个方案设为默认（写回 `theme.mode`）
    pub fn set_default_scheme(&mut self, id: &str) -> bool {
        if !self.scheme_exists(id) {
            return false;
        }
        self.theme.mode = id.to_string();
        true
    }

    /// 当前画布属于哪个预设（按 w/h 比例 + 尺寸近似判断）
    pub fn ratio_label(&self) -> &'static str {
        let r = self.meta.w / self.meta.h.max(1.0);
        for (label, w, h) in RATIOS {
            if (r - w / h).abs() < 0.02 {
                return label;
            }
        }
        "自定义"
    }

    /// 换画布尺寸：内容等比缩到**全部装得下**（等同 PowerPoint 的「保证适合」），整体居中。
    /// 缩放系数 = min(newW/oldW, newH/oldH)；四周多出来的地方留画布背景。
    /// 字号/圆角/表格字号同乘该系数并夹到合法范围（防止多次切换后失效）。
    pub fn set_canvas(&mut self, w: f32, h: f32) {
        let (ow, oh) = (self.meta.w.max(1.0), self.meta.h.max(1.0));
        if (ow - w).abs() < 0.5 && (oh - h).abs() < 0.5 {
            return;
        }
        let k = (w / ow).min(h / oh);
        // 等比缩放后居中（宽度或高度方向刚好铺满，另一个方向留边）
        let dx = (w - ow * k) / 2.0;
        let dy = (h - oh * k) / 2.0;
        let r = |v: f32| (v * 10.0).round() / 10.0;
        for slide in &mut self.slides {
            for el in &mut slide.elements {
                el.frame.x = r(el.frame.x * k + dx);
                el.frame.y = r(el.frame.y * k + dy);
                el.frame.w = r(el.frame.w * k);
                el.frame.h = r(el.frame.h * k);
                match &mut el.props {
                    Props::Text { size, .. } => *size = r(*size * k).clamp(6.0, 400.0),
                    Props::Shape { radius, .. } => *radius = r(*radius * k).max(0.0),
                    Props::Table { size, .. } => *size = r(*size * k).clamp(8.0, 40.0),
                    // 图片：圆角跟着缩放，`nat`（原始像素）不跟着变（它是图的真相）
                    Props::Image { radius, .. } => *radius = r(*radius * k).clamp(0.0, 999.0),
                }
            }
        }
        self.meta.w = w;
        self.meta.h = h;
    }

    pub fn next_slide_id(&self) -> String {
        let mut n = self.slides.len() + 1;
        loop {
            let id = format!("s{n}");
            if !self.slides.iter().any(|s| s.id == id) {
                return id;
            }
            n += 1;
        }
    }
}

// ───────────────────────────── 导入 ─────────────────────────────

/// 概要模式（新建 PPT 概要）的预填骨架：3 页，`#` / `##` 各起一页。
pub fn outline_template() -> &'static str {
    "# 未命名演示\n\n`主题标签`\n\n> 一句话说明这次分享的主题。\n\n- 部门\n- 日期\n\n\
## 第一章：背景\n\n> 这一章讲什么\n\n- 标签一\n- 标签二\n\n\
### 第一页标题\n\n- 要点一\n- 要点二\n\n### 第二页标题\n\n- 要点一\n- 要点二\n\n\
## 第二章：方案\n\n- 标签\n\n### 方案概览\n\n- 要点一\n\n\
# THANKS\n\n> 感谢观看\n"
}

/// 概要里的页数：与 `slides_from_markdown` 同一套规则（`#` / `##` / `###` 且后跟一个空格）。
pub fn outline_heading_count(text: &str) -> usize {
    text.lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            (1..=3).contains(&hashes) && trimmed[hashes..].starts_with(' ')
        })
        .count()
}

/// 概要的第一个标题（去掉 `#`），作为工程 `meta.title`；没有标题时返回 None。
pub fn outline_first_title(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            let t = trimmed[hashes..].trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// Markdown 大纲 → 页列表：`#` / `##` / `###` 各起一页，其后到下一个标题之间的文字作正文。
/// 标题前的正文（可能没有标题）会被忽略。
#[allow(dead_code)] // 对外 API：只关心"页数/标题"的调用方（同步判断、测试、CLI）用这个，等价 dark 主题
pub fn slides_from_markdown(text: &str) -> Vec<Slide> {
    slides_from_markdown_with(text, "dark")
}

/// 同 `slides_from_markdown`，但按指定方案（`dark` / `light` / `jbf-blue` / `jbf-dark` …）的
/// `design.spec.pages` 排首页（封面）与尾页：页边距、字号、颜色、对齐、主标题是否渐变都来自主题。
pub fn slides_from_markdown_with(text: &str, scheme_id: &str) -> Vec<Slide> {
    let pages = parse_outline_pages(text);
    let total = pages.len();
    let design = theme_pages(scheme_id);
    let mut section_no = 0usize;
    pages
        .into_iter()
        .enumerate()
        .map(|(i, p)| md_page_to_slide(&p, i, total, &mut section_no, &design))
        .collect()
}

/// 取某方案的首页/尾页规范（没有 scheme 概念的地方传 ""，等价 dark）
fn theme_pages(scheme_id: &str) -> DesignPages {
    let t = themes();
    // dark/light 用 base.*，其它 id 查 schemes（内置方案或自定义方案），都没有就退回 dark
    let found = match scheme_id {
        "dark" => t.base.dark.design.spec.pages.clone(),
        "light" => t.base.light.design.spec.pages.clone(),
        id => t.schemes.get(id).and_then(|s| s.design.spec.pages.clone()),
    };
    found
        .or_else(|| t.base.dark.design.spec.pages.clone())
        .unwrap_or_default()
}

/// 概要里的一页（Markdown 解析后的中间结构）
#[derive(Debug, Default)]
struct MdPage {
    title: String,
    level: usize,
    /// `> 副标题`（第一行）→ 封面的 lead / 尾页的副标
    lead: Option<String>,
    /// `` `kicker` ``（第一行反引号包起来的小字）→ 封面的 badge
    kicker: Option<String>,
    /// 列表项（`- ` / `* ` / `1. `）→ 封面是 tag 行，内容页是要点
    bullets: Vec<String>,
    /// 段落行（原样保留）
    paras: Vec<String>,
    /// 原始顺序，内容页要把要点与段落按原顺序拼回正文
    order: Vec<(char, String)>,
}

/// Markdown 概要 → `MdPage` 列表。规则与 `outline_stats` / `outline_heading_count` 一致：
/// `#`–`###` 且后跟一个空格才开新页；`####` 及以上算页内小节。
fn parse_outline_pages(text: &str) -> Vec<MdPage> {
    let mut pages: Vec<MdPage> = Vec::new();
    for line in text.lines() {
        let t = line.trim_end();
        let trimmed = t.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=5).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            let title = trimmed[hashes..].trim().to_string();
            if hashes <= 3 {
                pages.push(MdPage { title, level: hashes, ..MdPage::default() });
            } else if let Some(p) = pages.last_mut() {
                p.paras.push(t.to_string());
                p.order.push(('p', t.to_string()));
            }
            continue;
        }
        let Some(p) = pages.last_mut() else { continue };
        if trimmed.is_empty() {
            continue;
        }
        // `> 副标题`（只认第一行，其余 `>` 当段落）
        if let Some(rest) = trimmed.strip_prefix('>') {
            let v = rest.trim().to_string();
            if p.lead.is_none() && !v.is_empty() {
                p.lead = Some(v.clone());
                p.order.push(('>', v));
            } else {
                p.paras.push(v.clone());
                p.order.push(('p', v));
            }
            continue;
        }
        // `` `kicker` ``（整行反引号包起来，只在表头位置认）
        if trimmed.len() >= 2 && trimmed.starts_with('`') && trimmed.ends_with('`') {
            let v = trimmed.trim_matches('`').trim().to_string();
            if p.kicker.is_none() && p.bullets.is_empty() && !v.is_empty() {
                p.kicker = Some(v.clone());
                p.order.push(('`', v));
                continue;
            }
        }
        // 列表项
        let bullet = strip_bullet(trimmed);
        if let Some(v) = bullet {
            p.bullets.push(v.clone());
            p.order.push(('b', v));
        } else {
            p.paras.push(t.to_string());
            p.order.push(('p', t.to_string()));
        }
    }
    pages
}

/// 去掉列表前缀（`- ` / `* ` / `+ ` / `1. ` / `1)`），不是列表项返回 None
fn strip_bullet(line: &str) -> Option<String> {
    for pre in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = line.strip_prefix(pre) {
            return Some(rest.trim().to_string());
        }
    }
    let digits: String = line.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &line[digits.len()..];
        for pre in [". ", ") ", "、"] {
            if let Some(r) = rest.strip_prefix(pre) {
                return Some(r.trim().to_string());
            }
        }
    }
    None
}

/// 尾页标题判定：`THANKS` / `THANK YOU` / `谢谢` / `感谢` / `谢谢观看` / `感谢观看` / `Q&A`
fn is_closing_title(title: &str) -> bool {
    let t = title.trim().trim_end_matches(['!', '！', '.', '。', '~', '～']).trim().to_lowercase();
    matches!(
        t.as_str(),
        "thanks" | "thank you" | "thankyou" | "谢谢" | "感谢" | "谢谢观看" | "感谢观看" | "谢谢大家" | "q&a" | "qa"
    )
}

/// 估算文本宽度（像素）：编辑器按内容量测字宽，这里给转换器一个够用的近似值
fn est_text_w(s: &str, size: f32) -> f32 {
    let n = s.chars().count() as f32;
    (n * size * 1.05).max(size * 2.0)
}

fn md_page_to_slide(p: &MdPage, i: usize, total: usize, section_no: &mut usize, design: &DesignPages) -> Slide {
    let id = format!("s{}", i + 1);
    let first = i == 0;
    let last = i + 1 == total;
    // 版式判定：
    //   · 首页 `#`  → 封面（title / cover）
    //   · 末页 THANKS（或末页 `#`）→ 尾页（closing / thanks）
    //   · `##`      → **章节页**（content / section）：大号序号 + 章节标题 + tag
    //   · `###` 及更深 → **章节下的独立 Slide**（content / content）
    if first && p.level == 1 {
        return cover_slide(&id, p, "h1", design.cover.as_ref());
    }
    if last && (is_closing_title(&p.title) || (p.level == 1 && total > 1)) {
        return closing_slide(&id, p, "h1", design.closing.as_ref());
    }
    if p.level == 2 {
        *section_no += 1;
        return section_slide(&id, p, *section_no, design.section.as_ref());
    }
    // 内容页（`###` 起的独立 Slide）：要点与段落按原顺序拼成正文（列表标记去掉）
    let body: Vec<String> = p
        .order
        .iter()
        .filter(|(k, _)| *k != '`')
        .map(|(_, s)| s.clone())
        .collect();
    make_slide_n("content", &id, &p.title, &body.join("\n"), "h2")
}

/// 章节页（对照 `bench/build/reference.hppt.json` 的 `s2`）：
/// 大号序号（`01`，accent）→ 章节标题（h2）→ 可选 `> 导语` → tag 行（章节里的 `- 标签`）
fn section_slide(id: &str, p: &MdPage, no: usize, spec: Option<&PageSpec>) -> Slide {
    let margin = spec.and_then(|s| s.margin).unwrap_or(60.0);
    let width = CANVAS_W - margin * 2.0;
    let mut y = spec.and_then(|s| s.top).unwrap_or(251.0);
    let mut els: Vec<Element> = Vec::new();
    let mut n = 0usize;
    let mut push_text = |els: &mut Vec<Element>, text: &str, frame: Frame, size: f32, weight: u32, color: &str, align: &str, classes: Vec<String>| {
        n += 1;
        els.push(text_element(&format!("{id}-e{n}"), text, frame, size, weight, color, align, classes));
    };

    // 大号序号：01 / 02 …
    let (nsize, nweight, ncolor, nalign, nh) =
        ts(spec.and_then(|s| s.num.as_ref()), 115.0, 800, "var(--accent)", "left", 115.0);
    let num_text = format!("{no:02}");
    let ngap = spec.and_then(|s| s.num.as_ref()).and_then(|x| x.gap).unwrap_or(4.0);
    push_text(&mut els, &num_text, Frame { x: margin, y, w: width, h: nh, rot: 0.0 }, nsize, nweight, &ncolor, &nalign, Vec::new());
    y += nh + ngap;

    // 章节标题（纯色 h2，不套渐变 —— 主标题才有渐变）
    let (tsize, tweight, tcolor, talign, th) =
        ts(spec.and_then(|s| s.title.as_ref()), 40.0, 800, "var(--fg)", "left", 48.0);
    let tgap = spec.and_then(|s| s.title.as_ref()).and_then(|x| x.gap).unwrap_or(12.0);
    push_text(&mut els, &p.title, Frame { x: margin, y, w: width, h: th, rot: 0.0 }, tsize, tweight, &tcolor, &talign, vec!["h2".to_string()]);
    y += th + tgap;

    if let Some(l) = &p.lead {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.lead.as_ref()), 17.0, 400, "var(--fg)", "left", 30.0);
        let gap = spec.and_then(|s| s.lead.as_ref()).and_then(|x| x.gap).unwrap_or(8.0);
        push_text(&mut els, l, Frame { x: margin, y, w: width, h, rot: 0.0 }, size, weight, &color, &align, Vec::new());
        y += h + gap;
    }

    // tag 行：章节里的列表项（最多 `tag.max`，缺省 3）
    let tag_max = spec.and_then(|s| s.tag.as_ref()).and_then(|x| x.max).unwrap_or(3);
    let tags: Vec<&String> = p.bullets.iter().take(tag_max).collect();
    if !tags.is_empty() {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.tag.as_ref()), 13.0, 400, "var(--muted)", "center", 28.0);
        let gap = spec.and_then(|s| s.tag.as_ref()).and_then(|x| x.gap).unwrap_or(12.0);
        y += gap;
        let mut x = margin;
        for tg in tags {
            let w = est_text_w(tg, size);
            push_text(&mut els, tg, Frame { x, y, w, h, rot: 0.0 }, size, weight, &color, &align, Vec::new());
            x += w + 10.0;
        }
    }
    Slide {
        id: id.to_string(),
        layout: "content".into(),
        name: p.title.clone(),
        notes: String::new(),
        kind: "section".into(),
        elements: els,
        step_mode: String::new(),
        spotlight: false,
    }
}

/// 标题类：`grad` 主题 → `["h1","h1-grad"]`（内置渐变类），`solid` → 只挂 `["h1"]`
fn title_classes(heading: &str, style: &str) -> Vec<String> {
    let mut v = vec![heading.to_string()];
    if style == "grad" {
        v.push("h1-grad".to_string());
    }
    v
}

fn ts(spec: Option<&TextSpec>, size: f32, weight: u32, color: &str, align: &str, h: f32) -> (f32, u32, String, String, f32) {
    match spec {
        Some(s) => (
            s.size.unwrap_or(size),
            s.weight.unwrap_or(weight),
            s.color.clone().unwrap_or_else(|| color.to_string()),
            s.align.clone().unwrap_or_else(|| align.to_string()),
            s.h.unwrap_or(h),
        ),
        None => (size, weight, color.to_string(), align.to_string(), h),
    }
}

/// 封面页：对照 `bench/build/reference.hppt.json` 的首页
/// （badge 小字 → 大标题 → lead 副标题 → tag 行），尺寸/颜色/对齐/渐变取主题 `design.spec.pages.cover`
fn cover_slide(id: &str, p: &MdPage, heading: &str, spec: Option<&PageSpec>) -> Slide {
    let margin = spec.and_then(|s| s.margin).unwrap_or(60.0);
    let width = CANVAS_W - margin * 2.0;
    let style = spec.map(|s| s.title_style.clone()).unwrap_or_default();
    let mut y = spec.and_then(|s| s.top).unwrap_or(262.0);
    let mut els: Vec<Element> = Vec::new();
    let mut n = 0usize;
    let mut push_text = |els: &mut Vec<Element>, text: &str, frame: Frame, size: f32, weight: u32, color: &str, align: &str, classes: Vec<String>| {
        n += 1;
        els.push(text_element(&format!("{id}-e{n}"), text, frame, size, weight, color, align, classes));
    };

    if let Some(k) = &p.kicker {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.badge.as_ref()), 12.0, 400, "var(--accent)", "center", 30.0);
        let gap = spec.and_then(|s| s.badge.as_ref()).and_then(|b| b.gap).unwrap_or(10.0);
        let w = est_text_w(k, size);
        push_text(&mut els, k, Frame { x: margin, y, w, h, rot: 0.0 }, size, weight, &color, &align, Vec::new());
        y += h + gap;
    }
    let (tsize, tmin, tweight, tcolor, talign, th) = {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.title.as_ref()), 54.0, 800, "var(--fg)", "left", 64.0);
        let min = spec
            .and_then(|s| s.title.as_ref())
            .and_then(|x| x.min_size)
            .unwrap_or(44.0);
        (size, min, weight, color, align, h)
    };
    let title_size = if p.title.chars().count() > 16 { tmin } else { tsize };
    push_text(
        &mut els,
        &p.title,
        Frame { x: margin, y, w: width, h: th, rot: 0.0 },
        title_size,
        tweight,
        &tcolor,
        &talign,
        title_classes(heading, &style),
    );
    let tgap = spec.and_then(|s| s.title.as_ref()).and_then(|x| x.gap).unwrap_or(12.0);
    y += th + tgap;
    if let Some(l) = &p.lead {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.lead.as_ref()), 17.0, 400, "var(--fg)", "left", 30.0);
        let gap = spec.and_then(|s| s.lead.as_ref()).and_then(|x| x.gap).unwrap_or(4.0);
        push_text(&mut els, l, Frame { x: margin, y, w: width, h, rot: 0.0 }, size, weight, &color, &align, Vec::new());
        y += h + gap;
    }
    // 标签行：封面里的列表项（最多 `tag.max`，缺省 3）→ 一排小字
    let tag_max = spec.and_then(|s| s.tag.as_ref()).and_then(|x| x.max).unwrap_or(3);
    let tags: Vec<&String> = p.bullets.iter().take(tag_max).collect();
    if !tags.is_empty() {
        let (size, weight, color, align, h) =
            ts(spec.and_then(|s| s.tag.as_ref()), 13.0, 400, "var(--muted)", "center", 28.0);
        let gap = spec.and_then(|s| s.tag.as_ref()).and_then(|x| x.gap).unwrap_or(16.0);
        y += gap;
        let mut x = margin;
        for tg in tags {
            let w = est_text_w(tg, size);
            push_text(&mut els, tg, Frame { x, y, w, h, rot: 0.0 }, size, weight, &color, &align, Vec::new());
            x += w + 10.0;
        }
        y += h + 12.0;
    }
    // 封面里还有段落（没被当成 lead/tags 的）：放到底部一行
    let rest: Vec<String> = p.paras.iter().filter(|s| !s.trim().is_empty()).cloned().collect();
    if !rest.is_empty() {
        push_text(
            &mut els,
            &rest.join(" "),
            Frame { x: margin, y: (y + 8.0).min(CANVAS_H - 60.0), w: width, h: 28.0, rot: 0.0 },
            14.0,
            400,
            "var(--muted)",
            "left",
            Vec::new(),
        );
    }
    Slide {
        id: id.to_string(),
        layout: "title".into(),
        name: p.title.clone(),
        notes: String::new(),
        kind: "cover".into(),
        elements: els,
        step_mode: String::new(),
        spotlight: false,
    }
}

/// 尾页：对照 reference 的 closing（居中大标题 + 一行副标），规范取 `design.spec.pages.closing`
fn closing_slide(id: &str, p: &MdPage, heading: &str, spec: Option<&PageSpec>) -> Slide {
    let margin = spec.and_then(|s| s.margin).unwrap_or(60.0);
    let width = CANVAS_W - margin * 2.0;
    let style = spec.map(|s| s.title_style.clone()).unwrap_or_default();
    let y = spec.and_then(|s| s.top).unwrap_or(310.0);
    let default_sub = spec
        .and_then(|s| s.sub.as_ref())
        .and_then(|x| x.text.clone())
        .unwrap_or_else(|| "感谢观看".to_string());
    let sub = p.lead.clone().or_else(|| p.paras.first().cloned()).unwrap_or(default_sub);
    let (tsize, tweight, tcolor, talign, th) =
        ts(spec.and_then(|s| s.title.as_ref()), 54.0, 800, "var(--fg)", "center", 64.0);
    let mut els = vec![text_element(
        &format!("{id}-e1"),
        &p.title,
        Frame { x: margin, y, w: width, h: th, rot: 0.0 },
        tsize,
        tweight,
        &tcolor,
        &talign,
        title_classes(heading, &style),
    )];
    if !sub.trim().is_empty() {
        let (ssize, sweight, scolor, salign, sh) =
            ts(spec.and_then(|s| s.sub.as_ref()), 17.0, 400, "var(--muted)", "center", 30.0);
        let gap = spec.and_then(|s| s.sub.as_ref()).and_then(|x| x.gap).unwrap_or(8.0);
        els.push(text_element(
            &format!("{id}-e2"),
            &sub,
            Frame { x: margin, y: y + th + gap, w: width, h: sh, rot: 0.0 },
            ssize,
            sweight,
            &scolor,
            &salign,
            Vec::new(),
        ));
    }
    Slide {
        id: id.to_string(),
        layout: "closing".into(),
        name: p.title.clone(),
        notes: String::new(),
        kind: "thanks".into(),
        elements: els,
        step_mode: String::new(),
        spotlight: false,
    }
}

/// 造一个普通文本元素（转换器用）
fn text_element(
    id: &str,
    text: &str,
    frame: Frame,
    size: f32,
    weight: u32,
    color: &str,
    align: &str,
    classes: Vec<String>,
) -> Element {
    Element {
        id: id.to_string(),
        frame,
        style: StyleMap::new(),
        classes,
        step: 0,
        focusable: false,
        step_effect: String::new(),
        action: None,
        focus_group: String::new(),
        hover_group: String::new(),
        foldable: None,
        states: None,
        transition: None,
        props: Props::Text {
            text: text.to_string(),
            size,
            weight,
            color: color.to_string(),
            align: align.to_string(),
        },
    }
}

/// 概要字符数上限（超出拒绝保存）：64k 字符已经能写一本书的提纲
pub const OUTLINE_MAX_CHARS: usize = 64_000;

/// 概要体检结果（阶段① 底部那一行 + 生成守卫用它）
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutlineStats {
    /// 能开一页的标题数（`#` / `##` / `###` + 空格）
    pub pages: usize,
    /// `- ` / `* ` / `1. ` 开头的要点行数
    pub bullets: usize,
    /// 提醒（如「第 12 行：`##标题` 缺空格」）
    pub warnings: Vec<String>,
}

/// 概要体检：页数 / 要点数 / 告警。规则与 `slides_from_markdown` 完全一致。
pub fn outline_stats(text: &str) -> OutlineStats {
    let mut st = OutlineStats::default();
    for (i, line) in text.lines().enumerate() {
        let no = i + 1;
        let trimmed = line.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if hashes > 0 {
            if hashes > 3 {
                // 4 个及以上 `#`：只是页内小节，不算开页
            } else if trimmed[hashes..].starts_with(' ') {
                if trimmed[hashes..].trim().is_empty() {
                    st.warnings
                        .push(format!("第 {no} 行：标题后面没有文字，不会开页"));
                } else {
                    st.pages += 1;
                }
            } else {
                st.warnings.push(format!(
                    "第 {no} 行：`#` 后面少了空格（应为 `{} 标题`）",
                    "#".repeat(hashes)
                ));
            }
            continue;
        }
        let is_bullet = trimmed.starts_with("- ")
            || trimmed.starts_with("* ")
            || trimmed
                .split_once(". ")
                .map(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
                .unwrap_or(false);
        if is_bullet {
            st.bullets += 1;
        }
    }
    if st.pages == 0 {
        st.warnings
            .push("还没有任何标题页：写一行 `## 标题` 就能开一页".to_string());
    }
    st
}

/// 从幻灯片反推概要（阶段①「回读」的最后一道退路）：
///
/// 每页一行 `## 页标题`，该页每个文本元素一行 `- 文字`。
/// 不用 `#`（`#` 在解析规则里也会开一页，会多出一页）。
/// 幻灯片 → 概要 Markdown（与 `slides_from_markdown` 互逆）。
///
/// 首页/尾页按同一套约定写回：`# 标题` + `` `badge` `` + `> 副标题` + `- 标签` / `# THANKS` + `> 感谢观看`；
/// 内容页仍是 `## 标题` + `- 要点`。内容页的标题类（h1–h5）决定用几个 `#`。
pub fn outline_from_deck(deck: &Deck) -> String {
    let mut out = String::new();
    let total = deck.slides.len();
    for (i, slide) in deck.slides.iter().enumerate() {
        let name = slide.short_title_max(40);
        let name = if name.is_empty() || name == "(无标题)" {
            format!("第 {} 页", i + 1)
        } else {
            name
        };
        let last = i + 1 == total;
        let closing = slide.layout == "closing" || (last && is_closing_title(&name));
        let cover = slide.layout == "title" && !closing;
        let section = !cover && !closing && (slide.kind == "section" || slide.layout == "section");

        // 层级：封面/尾页 = `#`（主标题）· 章节页 = `##` · 章节下的独立 Slide = `###`
        if cover || closing {
            out.push_str(&format!("# {name}\n\n"));
            let parts = text_parts(slide);
            if cover {
                if let Some(k) = parts.kicker {
                    out.push_str(&format!("`{k}`\n\n"));
                }
                if let Some(l) = parts.lead {
                    out.push_str(&format!("> {l}\n\n"));
                }
                let has_tags = !parts.tags.is_empty();
                for tg in &parts.tags {
                    out.push_str(&format!("- {tg}\n"));
                }
                if has_tags {
                    out.push('\n');
                }
            } else if let Some(l) = parts.lead {
                out.push_str(&format!("> {l}\n\n"));
            }
            continue;
        }
        if section {
            out.push_str(&format!("## {name}\n\n"));
            let parts = text_parts(slide);
            if let Some(l) = &parts.lead {
                out.push_str(&format!("> {l}\n\n"));
            }
            for tg in &parts.tags {
                out.push_str(&format!("- {tg}\n"));
            }
            out.push('\n');
            continue;
        }
        out.push_str(&format!("### {name}\n\n"));
        let mut any = false;
        for el in &slide.elements {
            if let Props::Text { text, .. } = &el.props {
                for line in text.lines() {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    out.push_str(&format!("- {line}\n"));
                    any = true;
                }
            }
        }
        if !any {
            out.push_str("- \n");
        }
        out.push('\n');
    }
    out.trim_end().to_string() + "\n"
}

/// 封面/尾页里的文本元素 → 按角色拆成 (badge / 副标题 / 标签)
///
/// 先认命名样式类（`badge` / `lead` / `tag` / `thanks-sub`），没有类就按字号猜
/// （≤13.5px 的小字：第一个是 badge、其余是 tag；14–24px 是副标题）。
#[derive(Default)]
struct TextParts {
    kicker: Option<String>,
    lead: Option<String>,
    tags: Vec<String>,
}

fn text_parts(slide: &Slide) -> TextParts {
    let mut parts = TextParts::default();
    let mut small: Vec<String> = Vec::new();
    for el in &slide.elements {
        let Props::Text { text, size, .. } = &el.props else { continue };
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let has = |name: &str| el.classes.iter().any(|c| c == name);
        // 章节页的大号序号（`01` / `02` …）：纯数字 + 超大字号 → 既不是页标题也不是 tag
        if *size >= 80.0 && text.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if has("h1") || has("h2") || has("h3") || *size >= 40.0 {
            continue; // 大标题 = 页标题，已写在 `# …` 上
        }
        if has("badge") || has("kicker") {
            parts.kicker = Some(text.clone());
        } else if has("tag") {
            parts.tags.push(text.clone());
        } else if has("lead") || has("thanks-sub") {
            if parts.lead.is_none() {
                parts.lead = Some(text.clone());
            }
        } else if *size <= 13.5 {
            small.push(text.clone());
        } else if parts.lead.is_none() && *size >= 14.0 && *size <= 24.0 {
            parts.lead = Some(text.clone());
        }
    }
    // 没有类时：最小的一批小字里，第一个当 badge，其余当 tag
    if parts.kicker.is_none() && !small.is_empty() {
        parts.kicker = Some(small.remove(0));
    }
    parts.tags.extend(small);
    parts
}

// ───────────────────────────── 文件后缀判断 ─────────────────────────────

/// 路径是否以指定后缀结尾（大小写不敏感）
pub fn has_suffix_ci(path: &std::path::Path, suffix: &str) -> bool {
    path.file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()))
        .unwrap_or(false)
}

/// 是不是工程文件（`*.hppt.json`）
pub fn is_deck_file(path: &std::path::Path) -> bool {
    has_suffix_ci(path, ".hppt.json")
}

/// 是不是 Markdown 大纲（`.md` / `.markdown` / `.txt`）
pub fn is_markdown_file(path: &std::path::Path) -> bool {
    has_suffix_ci(path, ".md") || has_suffix_ci(path, ".markdown") || has_suffix_ci(path, ".txt")
}

// ───────────────────────────── 校验 ─────────────────────────────

/// 颜色只允许 `#rrggbb` 或 `var(--name)`（A2 抓出的静默丢失点）
pub fn valid_color(c: &str) -> bool {
    let c = c.trim();
    if let Some(hex) = c.strip_prefix('#') {
        return hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit());
    }
    if let Some(inner) = c.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        let name = inner.trim();
        return name.starts_with("--")
            && name.len() > 2
            && name[2..]
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
    }
    c == "transparent"
}

/// 样式属性名是否在白名单里（几何/层级类属性不在其中，由 frame / 数组顺序统一控制）
pub fn valid_style_key(k: &str) -> bool {
    STYLE_WHITELIST.contains(&k)
}

/// 样式值：不能是空的、不能带能跳出声明/标签的字符、不能带 url() 之类的外部请求
pub fn valid_style_value(v: &str) -> bool {
    let v = v.trim();
    if v.is_empty() || v.len() > 200 {
        return false;
    }
    if v.chars()
        .any(|c| matches!(c, ';' | '{' | '}' | '<' | '>' | '\n' | '\r' | '\\'))
    {
        return false;
    }
    let lower = v.to_ascii_lowercase();
    !["url(", "expression(", "javascript:", "@import"]
        .iter()
        .any(|bad| lower.contains(bad))
}

/// 填充：纯色 / var(--x) / 渐变（linear-、radial-、conic-gradient）
pub fn valid_fill(v: &str) -> bool {
    if valid_color(v) {
        return true;
    }
    let lower = v.trim().to_ascii_lowercase();
    ["linear-gradient(", "radial-gradient(", "conic-gradient("]
        .iter()
        .any(|p| lower.starts_with(p))
        && valid_style_value(v)
}

/// 图片初始框：等比、不超画布 60%、居中、小图不放大（1:1 像素）。
///
/// `nat` 缺失（或非法）时退化成 640×360（16:9）。
pub fn image_default_frame(nat: &[f32], canvas_w: f32, canvas_h: f32) -> Frame {
    let (nw, nh) = if nat.len() == 2 && nat[0] > 0.0 && nat[1] > 0.0 && nat[0].is_finite() && nat[1].is_finite() {
        (nat[0], nat[1])
    } else {
        (640.0, 360.0)
    };
    let maxw = canvas_w * 0.6;
    let maxh = canvas_h * 0.6;
    let k = (maxw / nw).min(maxh / nh).min(1.0);
    let mut w = (nw * k).round().max(1.0);
    let mut h = (nh * k).round().max(1.0);
    // 下限 120px（保比例：两边同步放大到最长边 ≥ 120）
    let min_side = 120.0;
    if w.max(h) < min_side {
        let up = min_side / w.max(h);
        w = (w * up).round().max(1.0);
        h = (h * up).round().max(1.0);
    }
    // 不超出画布
    w = w.min(canvas_w.round().max(1.0));
    h = h.min(canvas_h.round().max(1.0));
    Frame {
        x: ((canvas_w - w) / 2.0).round().max(0.0),
        y: ((canvas_h - h) / 2.0).round().max(0.0),
        w,
        h,
        rot: 0.0,
    }
}

/// 图片 `src` 的合法性（需配合 `deck.assets` 查表）：
///
/// * `asset:<16 位小写 hex>` → 必须已在 `assets` 里（悬空 = 错）
/// * `data:image/<白名单 mime>;base64,…` → 长度 ≤ [`IMG_MAX_INLINE_CHARS`]
///
/// 其它一律非法（不接受路径、http(s)、file:、javascript:）。
pub fn valid_image_src(src: &str, assets: &std::collections::BTreeMap<String, std::sync::Arc<str>>) -> bool {
    let s = src.trim();
    if let Some(key) = s.strip_prefix("asset:") {
        return valid_asset_key(key) && assets.contains_key(key);
    }
    valid_image_data_uri(s)
}

/// `data:image/<白名单 mime>;base64,…` 形态（不看表）
pub fn valid_image_data_uri(s: &str) -> bool {
    if s.len() > IMG_MAX_INLINE_CHARS {
        return false;
    }
    let Some(rest) = s.strip_prefix("data:image/") else {
        return false;
    };
    let Some(mime_end) = rest.find(';') else {
        return false;
    };
    let mime = &rest[..mime_end];
    if !IMG_MIMES.contains(&mime) {
        return false;
    }
    let tail = &rest[mime_end + 1..];
    match tail.strip_prefix("base64,") {
        Some(b) => !b.is_empty(),
        None => false,
    }
}

/// `Deck.assets` 的键：16 位小写 hex（ sha256 前 16 位）
pub fn valid_asset_key(k: &str) -> bool {
    k.len() == 16 && k.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// `object-position` 值：1–2 个 token，每个是关键词或「数字+（%|px）」（或裸数字 0）
pub fn valid_img_pos(v: &str) -> bool {
    let t = v.trim();
    if t.is_empty() || t.len() > 40 {
        return false;
    }
    let toks: Vec<&str> = t.split_whitespace().collect();
    if toks.is_empty() || toks.len() > 2 {
        return false;
    }
    toks.iter().all(|tok| {
        matches!(*tok, "left" | "right" | "top" | "bottom" | "center" | "0")
            || (tok.ends_with('%') || tok.ends_with("px"))
                && {
                    let num = tok
                        .strip_suffix('%')
                        .or_else(|| tok.strip_suffix("px"))
                        .unwrap_or("");
                    !num.is_empty()
                        && num.strip_prefix('-').unwrap_or(num).chars().all(|c| c.is_ascii_digit() || c == '.')
                        && num.parse::<f32>().is_ok()
                }
    })
}

/// 类名：小写字母/数字/连字符，首字符不能是连字符，≤32 字符
pub fn valid_class_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 32
        && n.chars().next().map(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).unwrap_or(false)
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `card muted` / `card, muted` → ["card", "muted"]（小写、去重、保序）
pub fn parse_classes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let name = raw.trim().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

pub fn classes_to_text(classes: &[String]) -> String {
    classes.join(" ")
}

/// `border:1px solid #38bdf8; padding:12px` → (style, 被拒绝的项)
pub fn parse_style(text: &str) -> (StyleMap, Vec<String>) {
    let mut map = StyleMap::new();
    let mut rejected = Vec::new();
    for part in text.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.split_once(':') {
            Some((k, v)) => {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim().to_string();
                if !valid_style_key(&k) {
                    rejected.push(format!("{k}（不支持或由 frame 控制）"));
                } else if !valid_style_value(&v) {
                    rejected.push(format!("{k}（值不合法）"));
                } else {
                    map.insert(k, v);
                }
            }
            None => rejected.push(format!("{part}（缺少冒号）")),
        }
    }
    (map, rejected)
}

/// StyleMap → 可编辑文本 `border: 1px solid #38bdf8; padding: 12px`
pub fn style_to_text(style: &StyleMap) -> String {
    style
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// 返回问题列表；空 = 通过。错误分两类：错误（必须拒绝）/ 提示（可保存）
pub fn validate(deck: &Deck) -> Vec<String> {
    let mut errs = Vec::new();

    if deck.slides.is_empty() {
        errs.push("演示里没有任何幻灯片".to_string());
    }
    if deck.outline.chars().count() > OUTLINE_MAX_CHARS {
        errs.push(format!(
            "概要太长（{} 字符，上限 {OUTLINE_MAX_CHARS}）",
            deck.outline.chars().count()
        ));
    }
    if deck.outline.contains('\u{0}') {
        errs.push("概要里有非法字符（NUL）".to_string());
    }

    // 图片资产表：键 = 16 位小写 hex，值 = 白名单 mime 的 data URI（长度受限）
    if deck.assets.len() > IMG_MAX_ASSETS {
        errs.push(format!(
            "assets 里图片太多（{} 张，上限 {IMG_MAX_ASSETS}）",
            deck.assets.len()
        ));
    }
    for (key, uri) in &deck.assets {
        if !valid_asset_key(key) {
            errs.push(format!("assets 的键 {key:?} 必须是 16 位小写十六进制"));
        } else if !valid_image_data_uri(uri) {
            errs.push(format!(
                "assets[{key}] 必须是 data:image/<{}>;base64,… 且 ≤ {IMG_MAX_INLINE_CHARS} 字符",
                IMG_MIMES.join("|")
            ));
        }
    }

    let mut slide_ids = std::collections::HashSet::new();
    let mut el_ids = std::collections::HashSet::new();

    for (i, slide) in deck.slides.iter().enumerate() {
        if !slide_ids.insert(slide.id.clone()) {
            errs.push(format!("第 {} 页：幻灯片 id 重复（{}）", i + 1, slide.id));
        }
        for el in &slide.elements {
            if !el_ids.insert(el.id.clone()) {
                errs.push(format!("第 {} 页：元素 id 重复（{}）", i + 1, el.id));
            }
            if el.frame.w < 0.0 || el.frame.h < 0.0 {
                errs.push(format!("{}：宽高不能为负", el.id));
            }
            match &el.props {
                Props::Text {
                    size, color, align, ..
                } => {
                    if !(6.0..=400.0).contains(size) {
                        errs.push(format!("{}：字号 {} 超出 6–400", el.id, size));
                    }
                    if !valid_color(color) {
                        errs.push(format!("{}：颜色 {color:?} 必须是 #rrggbb 或 var(--x)", el.id));
                    }
                    if !matches!(align.as_str(), "left" | "center" | "right") {
                        errs.push(format!("{}：对齐方式 {align:?} 不合法", el.id));
                    }
                }
                Props::Table { header, rows, size, .. } => {
                    if !(8.0..=40.0).contains(size) {
                        errs.push(format!("{}：表格字号 {} 超出 8–40", el.id, size));
                    }
                    if header.is_empty() && rows.is_empty() {
                        errs.push(format!("{}：表格没有内容", el.id));
                    }
                    let width = header.len().max(rows.iter().map(|r| r.len()).max().unwrap_or(0));
                    if rows.iter().any(|r| r.len() != width) {
                        errs.push(format!("{}：表格各行列数不一致", el.id));
                    }
                }
                Props::Shape { fill, .. } => {
                    if !valid_fill(fill) {
                        errs.push(format!(
                            "{}：填充 {fill:?} 必须是 #rrggbb / var(--x) / *-gradient(...)",
                            el.id
                        ));
                    }
                }
                Props::Image {
                    src,
                    alt,
                    fit,
                    radius,
                    pos,
                    nat,
                } => {
                    if !valid_image_src(src, &deck.assets) {
                        let short: String = src.chars().take(48).collect();
                        errs.push(format!(
                            "{}：图片 src {short:?} 只能是 asset:<16位hex>（且已在 assets 里）或 data:image/<mime>;base64,…",
                            el.id
                        ));
                    }
                    if alt.chars().count() > 200 {
                        errs.push(format!("{}：图片 alt 超过 200 字符", el.id));
                    }
                    if !IMG_FITS.contains(&fit.as_str()) {
                        errs.push(format!(
                            "{}：图片 fit {fit:?} 必须是 contain/cover/fill 之一",
                            el.id
                        ));
                    }
                    if !(0.0..=999.0).contains(radius) {
                        errs.push(format!("{}：图片圆角 {radius} 超出 0–999", el.id));
                    }
                    if !valid_img_pos(pos) {
                        errs.push(format!(
                            "{}：图片 pos {pos:?} 必须是 1–2 个关键词或「数字+%/px」（如 50% 50%）",
                            el.id
                        ));
                    }
                    if !nat.is_empty()
                        && (nat.len() != 2 || nat[0] <= 0.0 || nat[1] <= 0.0 || !nat[0].is_finite() || !nat[1].is_finite())
                    {
                        errs.push(format!("{}：图片 nat 必须为空或 [w,h] 且两值都 > 0", el.id));
                    }
                }
            }
            for (k, v) in &el.style {
                if !valid_style_key(k) {
                    errs.push(format!(
                        "{}：样式属性 {k:?} 不在白名单（几何/层级请改 frame 或层级按钮）",
                        el.id
                    ));
                } else if !valid_style_value(v) {
                    errs.push(format!("{}：样式 {k} 的值 {v:?} 不合法", el.id));
                }
            }
        }
    }

    // 页型
    for (i, slide) in deck.slides.iter().enumerate() {
        if !slide.kind.trim().is_empty() && !SLIDE_TYPES.contains(&slide.kind.trim()) {
            errs.push(format!(
                "第 {} 页：type {:?} 必须是 cover/section/toc/content/thanks 之一",
                i + 1,
                slide.kind
            ));
        }
    }

    // 过渡
    if !TRANSITION_TYPES.contains(&deck.transition.kind.as_str()) {
        errs.push(format!(
            "transition.type {:?} 必须是 fade/slide-y/slide-x/none 之一",
            deck.transition.kind
        ));
    }
    if !(0.0..=240.0).contains(&deck.transition.distance) {
        errs.push(format!("transition.distance {} 超出 0–240", deck.transition.distance));
    }
    if deck.transition.duration > 3000 {
        errs.push(format!("transition.duration {} 超过 3000ms", deck.transition.duration));
    }

    // 页型 + 步骤模式
    for (i, slide) in deck.slides.iter().enumerate() {
        let mode = slide.step_mode.trim();
        if !mode.is_empty() && !STEP_MODES.contains(&mode) {
            errs.push(format!(
                "第 {} 页：stepMode {mode:?} 必须是 none/reveal/focus 之一",
                i + 1
            ));
        }
        for el in &slide.elements {
            if el.step > 50 {
                errs.push(format!("{}：step {} 超过 50", el.id, el.step));
            }
            let eff = el.step_effect.trim();
            if !eff.is_empty() && !STEP_EFFECTS.contains(&eff) {
                errs.push(format!("{}：stepEffect {eff:?} 必须是 fade-up/fade/none 之一", el.id));
            }
        }
    }

    // 主题模式：`dark` / `light` / 内置方案 / deck 自定义方案 都行
    let mode = deck.theme.mode.trim();
    if !mode.is_empty() && !deck.scheme_exists(mode) {
        errs.push(format!("theme.mode={mode:?} 不是可用的方案 id（见 theme.schemes）"));
    }

    // 自动播放
    let ap = &deck.autoplay;
    if !(0.2..=60.0).contains(&ap.default_duration) {
        errs.push(format!(
            "autoplay.defaultDuration {} 超出 0.2–60 秒",
            ap.default_duration
        ));
    }
    if !(0.0..=30.0).contains(&ap.slide_delay) {
        errs.push(format!("autoplay.slideDelay {} 超出 0–30 秒", ap.slide_delay));
    }
    if !(0.0..=30.0).contains(&ap.auto_start_delay) {
        errs.push(format!(
            "autoplay.autoStartDelay {} 超出 0–30 秒",
            ap.auto_start_delay
        ));
    }
    for (sid, cfg) in &ap.slides {
        if !deck.slides.iter().any(|s| &s.id == sid) {
            errs.push(format!("autoplay.slides 里的 {sid:?} 不是本 deck 的页 id"));
        }
        if cfg.order.iter().any(|n| *n == 0) {
            errs.push(format!("autoplay[{sid}].order 的步号必须 ≥ 1"));
        }
        if cfg.durations.iter().any(|d| !(0.05..=60.0).contains(d)) {
            errs.push(format!("autoplay[{sid}].durations 里有超范围值（0.05–60 秒）"));
        }
    }

    // 明亮主题覆盖色
    for (name, value) in [
        ("bg", &deck.theme.light.bg),
        ("fg", &deck.theme.light.fg),
        ("accent", &deck.theme.light.accent),
        ("muted", &deck.theme.light.muted),
    ] {
        if let Some(v) = value {
            if !valid_color(v) {
                errs.push(format!("theme.light.{name}={v:?} 必须是 #rrggbb 或 var(--x)"));
            }
        }
    }

    // 外观方案校验
    for (id, sch) in &deck.theme.schemes {
        let ok_id = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && id.chars().next().map(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).unwrap_or(false);
        if !ok_id {
            errs.push(format!("scheme id {id:?} 只能用小写字母/数字/连字符"));
        }
        for (name, value) in [
            ("bg", &sch.colors.bg),
            ("fg", &sch.colors.fg),
            ("accent", &sch.colors.accent),
            ("muted", &sch.colors.muted),
        ] {
            if let Some(v) = value {
                if !valid_color(v) {
                    errs.push(format!("scheme {id}.colors.{name}={v:?} 必须是 #rrggbb 或 var(--x)"));
                }
            }
        }
    }
    // S5：action / foldable / states 校验
    let all_el_ids: std::collections::HashSet<&str> = deck
        .slides
        .iter()
        .flat_map(|s| s.elements.iter().map(|e| e.id.as_str()))
        .collect();
    let all_slide_ids: std::collections::HashSet<&str> =
        deck.slides.iter().map(|s| s.id.as_str()).collect();
    for slide in &deck.slides {
        for el in &slide.elements {
            if let Some(act) = &el.action {
                match act {
                    Action::Focus => {}
                    Action::Goto { slide: target } => {
                        if !all_slide_ids.contains(target.as_str()) {
                            errs.push(format!("{}：goto 指向不存在的页 {target:?}", el.id));
                        }
                    }
                    Action::Toggle { target } => {
                        if !all_el_ids.contains(target.as_str()) {
                            errs.push(format!("{}：toggle 指向不存在的元素 {target:?}", el.id));
                        }
                    }
                }
            }
            if let Some(f) = &el.foldable {
                for t in &f.targets {
                    if !all_el_ids.contains(t.as_str()) {
                        errs.push(format!("{}：foldable.targets 里的 {t:?} 不存在", el.id));
                    }
                }
            }
            if let Some(st) = &el.states {
                for (name, map) in [("hover", &st.hover), ("active", &st.active)] {
                    for (k, v) in map {
                        let ok_key = valid_style_key(k)
                            || matches!(k.as_str(), "transform" | "translate" | "scale" | "rotate");
                        if !ok_key {
                            errs.push(format!("{}：states.{name} 的属性 {k:?} 不在白名单", el.id));
                        } else if !valid_style_value(v) {
                            errs.push(format!("{}：states.{name}.{k} 的值 {v:?} 不合法", el.id));
                        }
                    }
                }
            }
            if let Some(t) = &el.transition {
                if t.duration > 3000 {
                    errs.push(format!("{}：transition.duration {} 超过 3000ms", el.id, t.duration));
                }
                for prop in &t.properties {
                    let ok = valid_style_key(prop)
                        || matches!(prop.as_str(), "transform" | "translate" | "opacity" | "all");
                    if !ok {
                        errs.push(format!("{}：transition.properties 里的 {prop:?} 不支持", el.id));
                    }
                }
            }
        }
    }

    // 标题默认排版（theme.headings）：键只能是 h1–h5
    for (level, map) in &deck.theme.headings {
        if !HEADING_LEVELS.contains(&level.as_str()) {
            errs.push(format!(
                "theme.headings 的键 {level:?} 只能是 h1/h2/h3/h4/h5"
            ));
        }
        for (k, v) in map {
            if !valid_style_key(k) {
                errs.push(format!("theme.headings.{level}：属性 {k:?} 不在白名单"));
            } else if !valid_style_value(v) {
                errs.push(format!("theme.headings.{level}：{k} 的值 {v:?} 不合法"));
            }
        }
    }

    // 命名样式表
    for (name, map) in &deck.styles {
        if !valid_class_name(name) {
            errs.push(format!("样式名 {name:?} 不合法（小写字母/数字/连字符，≤32）"));
        }
        for (k, v) in map {
            if !valid_style_key(k) {
                errs.push(format!("样式 .{name}：属性 {k:?} 不在白名单"));
            } else if !valid_style_value(v) {
                errs.push(format!("样式 .{name}：{k} 的值 {v:?} 不合法"));
            }
        }
    }

    // 元素引用的类必须已定义
    for slide in &deck.slides {
        for el in &slide.elements {
            for c in &el.classes {
                if !valid_class_name(c) {
                    errs.push(format!("{}：类名 {c:?} 不合法", el.id));
                } else if !class_exists(deck, c) {
                    errs.push(format!("{}：引用了未定义的样式类 .{c}", el.id));
                }
            }
        }
    }

    let theme_colors = [
        ("bg", &deck.theme.colors.bg),
        ("fg", &deck.theme.colors.fg),
        ("accent", &deck.theme.colors.accent),
        ("muted", &deck.theme.colors.muted),
    ];
    for (name, value) in theme_colors {
        if !valid_color(value) {
            errs.push(format!("主题色 {name}={value:?} 必须是 #rrggbb 或 var(--x)"));
        }
    }

    errs
}


// ───────────────────────────── 单元测试（cargo test，不需要 Chrome） ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_defaults_all_true() {
        // 缺省（`{}` 或完全没写 chrome）六个开关都应该是 true
        let c: Chrome = serde_json::from_str("{}").unwrap();
        assert!(c.progress && c.dots && c.counter && c.nav && c.outline && c.hint);
        let c2 = Chrome::default();
        assert!(c2.progress && c2.dots && c2.counter && c2.nav && c2.outline && c2.hint);
        let d: Deck = serde_json::from_str("{}").unwrap();
        assert!(d.chrome.hint && d.chrome.dots);
    }

    #[test]
    fn new_deck_is_valid() {
        let d = new_deck();
        assert_eq!(validate(&d), Vec::<String>::new());
        assert_eq!(d.slides.len(), 3);
        // 页型由 layout 推导
        assert_eq!(d.slides[0].eff_type(), "cover");
        assert_eq!(d.slides[2].eff_type(), "thanks");
    }

    #[test]
    fn json_roundtrip_keeps_everything() {
        let mut d = new_deck();
        d.css = ".x{color:red}".into();
        d.js = "void 0".into();
        d.styles.insert("card".into(), [("border".to_string(), "1px solid #fff".to_string())].into());
        d.chrome.dots = false;
        d.transition.kind = "fade".into();
        d.autoplay.enabled = true;
        d.theme.vars.insert("violet".into(), "#a78bfa".into());
        d.slides[0].elements[0].step = 2;
        d.slides[0].elements[0].focusable = true;
        d.slides[0].elements[0].action = Some(Action::Focus);
        d.slides[0].elements[0].classes = vec!["card".into()];
        let json = serde_json::to_string(&d).unwrap();
        let back: Deck = serde_json::from_str(&json).unwrap();
        assert_eq!(d, back);
    }

    #[test]
    fn rejects_bad_colors_and_ids() {
        let mut d = new_deck();
        d.slides[1].elements[0].id = d.slides[0].elements[0].id.clone(); // 重复 id
        if let Props::Text { color, .. } = &mut d.slides[0].elements[1].props {
            *color = "white".into(); // 命名色非法
        }
        let errs = validate(&d).join("；");
        assert!(errs.contains("id 重复"), "{errs}");
        assert!(errs.contains("必须是 #rrggbb"), "{errs}");
    }

    #[test]
    fn rejects_unknown_class_and_bad_action() {
        let mut d = new_deck();
        d.slides[0].elements[0].classes = vec!["nope".into()];
        d.slides[0].elements[0].action = Some(Action::Goto { slide: "s999".into() });
        let errs = validate(&d).join("；");
        assert!(errs.contains("未定义的样式类"), "{errs}");
        assert!(errs.contains("goto 指向不存在的页"), "{errs}");
    }

    #[test]
    fn font_stack_adds_fallbacks() {
        // 空 → 默认无衬线兜底栈；新工程默认字体也是这一套
        assert_eq!(font_stack("   "), FALLBACK_SANS);
        assert_eq!(new_deck().theme.fonts.body, FALLBACK_SANS);
        assert_eq!(new_deck().theme.fonts.heading, FALLBACK_SANS);
        // 变量 / 关键字原样
        assert_eq!(font_stack("var(--font-body)"), "var(--font-body)");
        assert_eq!(font_stack("inherit"), "inherit");
        // 已带通用族 → 原样（顺序与引号都不动）
        assert_eq!(font_stack("Inter, sans-serif"), "Inter, sans-serif");
        assert_eq!(font_stack(r#"Georgia, "Times New Roman", serif"#), r#"Georgia, "Times New Roman", serif"#);
        // 单个字体名 → 补降级链（缺字体时降级到系统常见字体，而不是 Times）
        let s = font_stack("Inter");
        assert!(s.starts_with("Inter, "), "{s}");
        assert!(s.ends_with("sans-serif"), "{s}");
        // 降级链同时覆盖 Apple 与 Windows 的系统字体
        for k in ["system-ui", "-apple-system", "BlinkMacSystemFont", "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Microsoft YaHei", "sans-serif"] {
            assert!(s.contains(k), "缺 {k}: {s}");
        }
        // 多词字体名自动补引号
        let s = font_stack("Microsoft YaHei");
        assert!(s.starts_with(r#""Microsoft YaHei", "#), "{s}");
        assert!(s.ends_with("sans-serif"), "{s}");
        // 衬线 / 等宽 → 补对应那一条
        let s = font_stack("Songti SC");
        assert!(s.starts_with(r#""Songti SC", "#), "{s}");
        assert!(s.ends_with("serif"), "{s}");
        // 衬线链：macOS 的 Songti SC/STSong + Windows 的 SimSun/NSimSun
        for k in ["STSong", "SimSun", "NSimSun", "Times New Roman", "serif"] {
            assert!(s.contains(k), "缺 {k}: {s}");
        }
        assert!(!s.matches("\"Songti SC\"").count().gt(&1), "同名家族不重复：{s}");
        let s = font_stack("JetBrains Mono");
        assert!(s.ends_with("monospace"), "{s}");
        // 等宽链：macOS Menlo/Monaco(ui-monospace) + Windows Consolas/Cascadia Mono
        for k in ["ui-monospace", "Menlo", "Consolas", "Cascadia Mono", "monospace"] {
            assert!(s.contains(k), "缺 {k}: {s}");
        }
        // sans-serif 已显式写了就不当成 serif
        let s = font_stack("Noto Sans SC");
        assert!(s.ends_with("sans-serif"), "{s}");
        // 危险字符被剔掉（不会打穿 <style>）
        let s = font_stack("Inter; } body{color:red");
        assert!(!s.contains(';') && !s.contains('{') && !s.contains('}'), "{s}");
        assert!(s.contains("Inter"), "{s}");
        assert!(s.ends_with("sans-serif") && !s.contains('<'), "{s}");
    }

    #[test]
    fn heading_classes_are_builtin_and_markdown_maps_levels() {
        let d = new_deck();
        // h1–h5 内置默认：字体用 --font-heading，字号/权重/颜色齐备
        for (level, size, weight) in [
            ("h1", "56px", "800"),
            ("h2", "40px", "800"),
            ("h3", "30px", "700"),
            ("h4", "24px", "700"),
            ("h5", "20px", "600"),
        ] {
            let m = d.heading_style(level);
            assert_eq!(m.get("font-family").map(String::as_str), Some("var(--font-heading)"), "{level}");
            assert_eq!(m.get("font-size").map(String::as_str), Some(size), "{level}");
            assert_eq!(m.get("font-weight").map(String::as_str), Some(weight), "{level}");
            assert!(m.contains_key("color"), "{level} 应有颜色");
            assert!(class_exists(&d, level));
        }
        // theme.headings 逐属性覆盖内置默认（没写的属性保留）
        let mut d = new_deck();
        d.theme.headings.insert(
            "h1".into(),
            [("font-size".to_string(), "72px".to_string())].into_iter().collect(),
        );
        let m = d.heading_style("h1");
        assert_eq!(m.get("font-size").map(String::as_str), Some("72px"));
        assert_eq!(m.get("font-weight").map(String::as_str), Some("800"), "没写的属性应沿用内置默认");
        assert!(validate(&d).is_empty(), "{:?}", validate(&d));
        // 非法级别键 / 非法属性要被校验拦住
        d.theme.headings.insert("h9".into(), StyleMap::new());
        d.theme.headings.insert(
            "h2".into(),
            [("position".to_string(), "absolute".to_string())].into_iter().collect(),
        );
        let errs = validate(&d).join("；");
        assert!(errs.contains("h1/h2/h3/h4/h5"), "{errs}");
        assert!(errs.contains("不在白名单"), "{errs}");

        // markdown 层级 → 版式 + 标题类：`#` 主标题(h1)、`##` 章节页、`###` 章节下独立 Slide（都挂 h2）
        let md = "# 封面\n- 副标题\n\n## 第一章\n- 标签\n\n### 第一页\n- 要点\n\n### 第二页\n- 要点\n";
        let slides = slides_from_markdown(md);
        assert_eq!(slides.len(), 4);
        // 封面（dark 主题 titleStyle=grad）→ h1 + 内置渐变类 h1-grad
        assert_eq!(slides[0].elements[0].classes, vec!["h1".to_string(), "h1-grad".to_string()]);
        // 章节页：大号序号（无标题类）→ 章节标题 h2
        assert_eq!(slides[1].kind, "section");
        assert!(slides[1].elements[0].classes.is_empty(), "序号不挂标题类");
        assert_eq!(slides[1].elements[1].classes, vec!["h2".to_string()], "章节标题挂 h2");
        assert_eq!(slides[1].text_nth(1), "第一章", "序号之后的第 2 个文本是章节标题");
        // 独立 Slide：标题同样 h2（纯色）
        assert_eq!(slides[2].kind, "content");
        assert_eq!(slides[2].elements[0].classes, vec!["h2".to_string()]);
        // 纯色标题的主题（jbf-blue：京北方平面规范）→ 封面只挂 h1，不加渐变类
        let solid = slides_from_markdown_with(md, "jbf-blue");
        assert_eq!(solid[0].elements[0].classes, vec!["h1".to_string()]);
        // light 现在也是渐变（titleStyle:grad）
        let l = slides_from_markdown_with(md, "light");
        assert_eq!(l[0].elements[0].classes, vec!["h1".to_string(), "h1-grad".to_string()]);
        // 生成的工程能通过校验（h1–h5 不用先在 deck.styles 里定义）
        let mut deck = new_deck();
        deck.slides = slides;
        assert!(validate(&deck).is_empty(), "{:?}", validate(&deck));
        // make_slide 默认级别：title/closing → h1，content → h2；make_slide_n 可指定
        assert_eq!(make_slide("title", "t1", "T", "").elements[1].classes, vec!["h1".to_string()]);
        assert_eq!(make_slide("content", "t2", "T", "").elements[0].classes, vec!["h2".to_string()]);
        assert_eq!(make_slide_n("content", "t3", "T", "", "h3").elements[0].classes, vec!["h3".to_string()]);
        assert!(make_slide_n("content", "t4", "T", "", "").elements[0].classes.is_empty());
    }

    #[test]
    fn table_element_checks() {
        let mut d = new_deck();
        d.slides[1].elements.push(Element {
            id: "tbl".into(),
            frame: Frame { x: 0.0, y: 0.0, w: 400.0, h: 200.0, rot: 0.0 },
            props: Props::Table {
                header: vec!["a".into(), "b".into()],
                rows: vec![vec!["1".into()]], // 列数不一致
                size: 14.0,
                stripe: false,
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
        assert!(validate(&d).join("；").contains("列数不一致"));
    }

    // ───────────────────────── 图片元素（image） ─────────────────────────

    fn img_el(id: &str, props: Props) -> Element {
        Element {
            id: id.into(),
            frame: Frame { x: 0.0, y: 0.0, w: 400.0, h: 300.0, rot: 0.0 },
            props,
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
        }
    }

    fn img_props(src: &str) -> Props {
        Props::Image {
            src: src.into(),
            alt: String::new(),
            fit: "contain".into(),
            radius: 0.0,
            pos: "50% 50%".into(),
            nat: vec![640.0, 360.0],
        }
    }

    #[test]
    fn image_src_forms_are_validated() {
        let key = "9f2c1a4b7d0e5f38";
        let mut d = new_deck();
        d.assets.insert(
            key.into(),
            std::sync::Arc::from(format!("data:image/png;base64,{}", "A".repeat(64))),
        );
        // 合法：asset:<已存在的 hash>
        d.slides[1].elements.push(img_el("s2-img", img_props(&format!("asset:{key}"))));
        assert!(validate(&d).is_empty(), "{:?}", validate(&d));
        // 合法：data:image/<白名单 mime>;base64,…（Q3）
        let mut d2 = new_deck();
        d2.slides[1].elements.push(img_el(
            "s2-img",
            img_props(&format!("data:image/svg+xml;base64,{}", "A".repeat(16))),
        ));
        assert!(validate(&d2).is_empty(), "{:?}", validate(&d2));

        // 各类非法 src
        for bad in [
            "asset:0000000000000000",            // 悬空引用
            "assets/x.png",                     // 磁盘路径（Q1 已否决）
            "https://example.com/a.png",        // 外链
            "file:///tmp/a.png",                // 绝对路径
            "javascript:alert(1)",              // 脚本
            "data:text/html;base64,PHNjcmlwdD4=", // 非图片 mime
            "data:image/tiff;base64,AAAA",      // 非白名单 mime
            "data:image/png,notbase64",         // 缺 base64,
            "data:image/png;base64,",            // 空内容
        ] {
            let mut dd = new_deck();
            dd.slides[1].elements.push(img_el("s2-img", img_props(bad)));
            let errs = validate(&dd).join("；");
            assert!(errs.contains("图片 src"), "{bad:?} 竟然通过了：{errs}");
        }

        // 其它字段约束
        let mut d3 = new_deck();
        d3.assets.insert(
            key.into(),
            std::sync::Arc::from(format!("data:image/png;base64,{}", "A".repeat(64))),
        );
        d3.slides[1].elements.push(img_el(
            "s2-img",
            Props::Image {
                src: format!("asset:{key}"),
                alt: "说".repeat(201),
                fit: "stretch".into(),
                radius: 1000.0,
                pos: "50% 50% 50%".into(),
                nat: vec![-1.0, 2.0],
            },
        ));
        let errs = validate(&d3).join("；");
        assert!(errs.contains("alt 超过 200"), "{errs}");
        assert!(errs.contains("fit"), "{errs}");
        assert!(errs.contains("圆角"), "{errs}");
        assert!(errs.contains("pos"), "{errs}");
        assert!(errs.contains("nat"), "{errs}");

        // assets 表的键/值也要校验
        let mut d4 = new_deck();
        d4.assets.insert("NOT-A-KEY".into(), std::sync::Arc::from("data:image/png;base64,AAAA"));
        d4.assets.insert("0123456789abcdef".into(), std::sync::Arc::from("data:text/html;base64,AAAA"));
        let errs = validate(&d4).join("；");
        assert!(errs.contains("assets 的键"), "{errs}");
        assert!(errs.contains("assets[0123456789abcdef]"), "{errs}");
    }

    #[test]
    fn deck_without_images_serializes_without_assets_field() {
        // 老工程零迁移：没有图片时，序列化结果里不应该出现 assets 字段
        let d = new_deck();
        let json = serde_json::to_string(&d).unwrap();
        assert!(!json.contains("\"assets\""), "{json}");
        // 并且能回读
        let back: Deck = serde_json::from_str(&json).unwrap();
        assert!(back.assets.is_empty());
    }

    #[test]
    fn image_pos_and_src_helpers() {
        assert!(valid_img_pos("50% 50%"));
        assert!(valid_img_pos("center"));
        assert!(valid_img_pos("left top"));
        assert!(valid_img_pos("0 100%"));
        assert!(valid_img_pos("-12px 30%"));
        assert!(!valid_img_pos(""));
        assert!(!valid_img_pos("50% 50% 50%"));
        assert!(!valid_img_pos("center;background:red"));
        assert!(!valid_img_pos("50%%"));
        assert!(valid_asset_key("9f2c1a4b7d0e5f38"));
        assert!(!valid_asset_key("9F2C1A4B7D0E5F38"));
        assert!(!valid_asset_key("9f2c"));
    }

    #[test]
    fn action_text_roundtrip() {
        for a in [None, Some(Action::Focus), Some(Action::Goto { slide: "s3".into() }),
                  Some(Action::Toggle { target: "s1-e2".into() })] {
            let t = action_to_text(&a);
            assert_eq!(parse_action(&t).unwrap(), a, "{t}");
        }
        assert!(parse_action("goto").is_err());
        assert!(parse_action("jump s1").is_err());
    }

    #[test]
    fn style_text_roundtrip_and_rejects() {
        let (m, rej) = parse_style("border:1px solid #38bdf8; padding:12px 16px");
        assert!(rej.is_empty());
        assert_eq!(m.len(), 2);
        assert_eq!(style_to_text(&m), "border: 1px solid #38bdf8; padding: 12px 16px");

        // 几何属性不在白名单；外链（url()）被拒；普通值原样接受
        let (m2, rej2) = parse_style("left:10px; padding:1px; background:url(x.png)");
        assert!(m2.contains_key("padding"));
        assert!(!m2.contains_key("left"));
        assert!(!m2.contains_key("background"));
        assert!(rej2.iter().any(|r| r.contains("left")));
        assert!(rej2.iter().any(|r| r.contains("background")));
    }

    #[test]
    fn file_suffix_checks() {
        use std::path::Path;
        assert!(is_deck_file(Path::new("/a/b/我的演示.hppt.json")));
        assert!(is_deck_file(Path::new("/a/b/DECK.HPPT.JSON")));
        assert!(!is_deck_file(Path::new("/a/b/deck.json")));
        assert!(!is_deck_file(Path::new("/a/b/deck.html")));
        assert!(is_markdown_file(Path::new("/a/b/outline.md")));
        assert!(is_markdown_file(Path::new("/a/b/outline.MARKDOWN")));
        assert!(is_markdown_file(Path::new("/a/b/outline.txt")));
        assert!(!is_markdown_file(Path::new("/a/b/outline.docx")));
    }

    #[test]
    fn outline_template_is_valid_and_countable() {
        let tpl = outline_template();
        // 模板本身就能导出 7 页：封面 + 2 章节页 + 3 独立 Slide + 尾页
        assert_eq!(outline_heading_count(tpl), 7);
        assert_eq!(slides_from_markdown(tpl).len(), 7);
        assert_eq!(slides_from_markdown(tpl)[0].layout, "title", "首页 = 封面");
        assert_eq!(slides_from_markdown(tpl)[1].kind, "section", "`##` = 章节页");
        assert_eq!(slides_from_markdown(tpl)[2].kind, "content", "`###` = 独立 Slide");
        assert_eq!(slides_from_markdown(tpl)[6].layout, "closing", "末页 = 尾页");
        assert_eq!(outline_first_title(tpl).as_deref(), Some("未命名演示"));
        // 没有标题 / 标题没空格 → 不算
        assert_eq!(outline_heading_count("就是一段话\n#没有空格"), 0);
        assert_eq!(outline_first_title("没有标题"), None);
        // 四级标题不算页，与 slides_from_markdown 一致
        assert_eq!(outline_heading_count("# A\n#### 不算\n### C"), 2);
    }



    #[test]
    fn markdown_cover_and_closing_match_reference() {
        // 对照 bench/build/reference.hppt.json 的首页 / 章节页 / 尾页写法
        let md = "# Pi Agent 介绍\n\n`技术分享 · 2026`\n\n> 极简、可扩展的终端 AI 编程智能体\n\n\
- 技术分享\n- 大数据事业部\n- 2026-11-04\n\n\n## 第一章：背景\n\n> 这一章讲什么\n\n- 标签一\n\n\n\
### 第一页标题\n\n- 要点一\n- 要点二\n\n\n# THANKS\n\n> 感谢观看\n";
        let slides = slides_from_markdown(md);
        assert_eq!(slides.len(), 4, "封面 + 章节页 + 独立 Slide + 尾页");

        // ① 首页 = 封面版式（title/cover），元素依次是 badge / 标题 / 副标 / 3 个 tag
        let cover = &slides[0];
        assert_eq!(cover.layout, "title");
        assert_eq!(cover.kind, "cover");
        assert_eq!(cover.text_nth(0), "技术分享 · 2026", "第 0 个文本元素是 badge");
        assert_eq!(cover.text_nth(1), "Pi Agent 介绍");
        let texts: Vec<String> = cover
            .elements
            .iter()
            .filter_map(|e| match &e.props {
                Props::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            texts,
            vec![
                "技术分享 · 2026".to_string(),
                "Pi Agent 介绍".to_string(),
                "极简、可扩展的终端 AI 编程智能体".to_string(),
                "技术分享".to_string(),
                "大数据事业部".to_string(),
                "2026-11-04".to_string(),
            ]
        );
        // 标题挂 h1 + 内置渐变类（dark 的 titleStyle=grad）；badge 用 accent、tag 用 muted
        let title_el = &cover.elements[1];
        assert_eq!(title_el.classes, vec!["h1".to_string(), "h1-grad".to_string()]);
        assert_eq!(cover.elements[0].frame.x, 64.0, "dark 的 margin=64 来自主题");
        match &title_el.props {
            Props::Text { size, weight, color, align, .. } => {
                assert_eq!((*size, *weight), (54.0, 800));
                assert_eq!(color, "var(--fg)");
                assert_eq!(align, "left");
            }
            _ => panic!("标题应是文本元素"),
        }
        match &cover.elements[0].props {
            Props::Text { size, color, .. } => {
                assert_eq!(*size, 12.0);
                assert_eq!(color, "var(--accent)");
            }
            _ => panic!("badge 应是文本元素"),
        }
        // 元素自上而下排（badge < 标题 < 副标 < tag 行），且都在画布内
        let ys: Vec<f32> = cover.elements.iter().map(|e| e.frame.y).collect();
        assert!(ys.windows(2).all(|w| w[0] <= w[1]), "应自上而下：{ys:?}");
        assert!(ys[0] < ys[1] && ys[1] < ys[2] && ys[2] < ys[3], "{ys:?}");
        assert!(cover.elements.iter().all(|e| e.frame.y + e.frame.h <= 720.0));
        assert!(cover.elements.iter().all(|e| e.frame.h > 0.0 && e.frame.w > 0.0));

        // ② 章节页（`##`）：大号序号 01 → 章节标题 h2 → 导语 → tag
        let sec = &slides[1];
        assert_eq!((sec.layout.as_str(), sec.kind.as_str()), ("content", "section"));
        assert_eq!(sec.text_nth(0), "01");
        assert_eq!(sec.text_nth(1), "第一章：背景");
        assert_eq!(sec.text_nth(2), "这一章讲什么");
        assert_eq!(sec.text_nth(3), "标签一");
        assert_eq!(sec.elements[1].classes, vec!["h2".to_string()], "章节标题纯色 h2");
        match &sec.elements[0].props {
            Props::Text { size, weight, color, .. } => {
                assert_eq!((*size, *weight), (115.0, 800), "序号 115px/800");
                assert_eq!(color, "var(--accent)");
            }
            _ => panic!("序号应是文本元素"),
        }

        // ③ 章节下的独立 Slide（`###`）：纯色 h2 标题 + 要点（去掉 `- `）
        let page = &slides[2];
        assert_eq!(page.kind, "content");
        assert_eq!(page.text_nth(0), "第一页标题");
        assert_eq!(page.text_nth(1), "要点一\n要点二");
        assert_eq!(page.elements[0].classes, vec!["h2".to_string()]);

        // ④ 尾页 = closing/thanks：居中大标题 + 一行 muted 副标
        let end = &slides[3];
        assert_eq!(end.layout, "closing");
        assert_eq!(end.kind, "thanks");
        assert_eq!(end.elements.len(), 2);
        assert_eq!(end.text_nth(0), "THANKS");
        assert_eq!(end.text_nth(1), "感谢观看");
        match &end.elements[1].props {
            Props::Text { size, color, align, .. } => {
                assert_eq!(*size, 17.0);
                assert_eq!(color, "var(--muted)");
                assert_eq!(align, "center");
            }
            _ => panic!("副标应是文本元素"),
        }

        // ④ᵇ 换成纯色标题的主题：封面不挂 h1-grad，页边距跟主题（jbf-blue margin=60）
        let jb = slides_from_markdown_with(md, "jbf-blue");
        assert_eq!(jb[0].elements[1].classes, vec!["h1".to_string()], "jbf-blue 是纯色标题");
        assert_eq!(jb[0].elements[0].frame.x, 60.0, "jbf-blue 的 margin=60");
        assert_eq!(jb[1].elements[0].frame.x, 60.0, "章节页也跟主题 margin");
        assert_eq!(jb[1].kind, "section", "章节页在任何主题下都是 section");
        let dk2 = slides_from_markdown_with(md, "jbf-dark");
        assert_eq!(dk2[0].elements[1].classes, vec!["h1".to_string(), "h1-grad".to_string()]);
        assert_eq!(dk2[0].elements[0].frame.x, 60.0);
        // light：主标题也是渐变，边距 64
        let lt = slides_from_markdown_with(md, "light");
        assert_eq!(lt[0].elements[1].classes, vec!["h1".to_string(), "h1-grad".to_string()], "light 封面渐变");
        assert_eq!(lt[3].elements[0].classes, vec!["h1".to_string(), "h1-grad".to_string()], "light 尾页渐变");
        assert_eq!(lt[0].elements[0].frame.x, 64.0);

        // ⑤ 没写 `> 感谢观看` 时给默认副标；整份 deck 仍然通过校验
        let bare = slides_from_markdown("# A\n\n## 章节\n\n### 页\n\n- x\n\n# 谢谢\n");
        assert_eq!(bare.last().unwrap().layout, "closing");
        assert_eq!(bare.last().unwrap().text_nth(1), "感谢观看");
        let mut d = new_deck();
        d.slides = slides;
        assert_eq!(validate(&d), Vec::<String>::new(), "转换结果应过校验");

        // ⑥ 反推概要要还原同一套约定（→ 再解析回来版式与文本一致）
        let back = outline_from_deck(&d);
        assert!(back.starts_with("# Pi Agent 介绍"), "{back}");
        assert!(back.contains("`技术分享 · 2026`"), "badge 应写成反引号：{back}");
        assert!(back.contains("> 极简、可扩展的终端 AI 编程智能体"), "副标应写成 `> `：{back}");
        assert!(back.contains("- 2026-11-04"), "tag 应写成列表项：{back}");
        assert!(back.contains("## 第一章：背景"), "章节页写成 `##`：{back}");
        assert!(back.contains("### 第一页标题"), "独立 Slide 写成 `###`：{back}");
        assert!(back.contains("# THANKS\n\n> 感谢观看"), "尾页：{back}");
        let again = slides_from_markdown(&back);
        assert_eq!(again.len(), 4);
        assert_eq!(again[0].layout, "title");
        assert_eq!(again[1].kind, "section", "反推后的章节页仍是 section：{back}");
        assert_eq!(again[3].layout, "closing");
        assert_eq!(again[0].text_nth(1), "Pi Agent 介绍");
        assert_eq!(again[3].text_nth(1), "感谢观看");
    }



    #[test]
    fn markdown_import_splits_by_heading() {
        // `##` = 章节页、`###` = 章节下的独立 Slide；`####` 不开页
        let md = "## 第一章\n\n> 导语\n\n- 标签 A\n\n### 第一页\n\n正文 A\n第二行\n\n### 第二页\n- 要点 B\n#### 页内小节\n";
        let slides = slides_from_markdown(md);
        assert_eq!(slides.len(), 3);
        // 章节页：序号 01 + 标题 + 导语 + tag
        let sec = &slides[0];
        assert_eq!((sec.layout.as_str(), sec.kind.as_str()), ("content", "section"));
        assert_eq!(sec.text_nth(0), "01");
        assert_eq!(sec.text_nth(1), "第一章");
        assert_eq!(sec.text_nth(2), "导语");
        assert_eq!(sec.text_nth(3), "标签 A");
        // 独立 Slide：标题 + 正文（要点与段落按原顺序、去掉列表标记）
        assert_eq!(slides[1].kind, "content");
        assert_eq!(slides[1].text_nth(0), "第一页");
        assert_eq!(slides[1].text_nth(1), "正文 A\n第二行");
        assert_eq!(slides[2].text_nth(0), "第二页");
        assert_eq!(slides[2].text_nth(1), "要点 B\n#### 页内小节", "`####` 不开页，留在正文里");
        // 没标题 → 空
        assert!(slides_from_markdown("就是一段话\n没有标题").is_empty());
        // 每页都能过校验
        let mut d = new_deck();
        d.slides = slides;
        assert_eq!(validate(&d), Vec::<String>::new());
    }

    #[test]
    fn outline_stats_counts_and_warns() {
        let tpl = outline_template();
        let st = outline_stats(tpl);
        assert_eq!(st.pages, 7, "模板 7 页：封面 + 2 章节页 + 3 独立 Slide + 尾页");
        assert_eq!(st.bullets, 10, "模板 10 条要点（tag 6 条 + 正文要点 4 条）");
        assert!(st.warnings.is_empty(), "模板无告警：{:?}", st.warnings);

        // `##标题` 缺空格 → 不开页 + 告警
        let st2 = outline_stats("# 标题\n##第一页\n- a\n");
        assert_eq!(st2.pages, 1);
        assert_eq!(st2.bullets, 1);
        assert_eq!(st2.warnings.len(), 1);
        assert!(st2.warnings[0].contains("少了空格"), "{:?}", st2.warnings);

        // 空概要：0 页 + 提示
        let st3 = outline_stats("   \n\n");
        assert_eq!(st3.pages, 0);
        assert!(st3.warnings.iter().any(|w| w.contains("还没有任何标题页")));
    }

    #[test]
    fn outline_from_deck_roundtrip() {
        // new_deck 的 3 页 → 反推概要 → 再解析，页数与标题一致
        let d = new_deck();
        let md = outline_from_deck(&d);
        let back = slides_from_markdown(&md);
        assert_eq!(back.len(), d.slides.len(), "页数应一致：\n{md}");
        for (a, b) in d.slides.iter().zip(back.iter()) {
            assert_eq!(a.short_title_max(40), b.short_title_max(40), "标题应一致：\n{md}");
        }
        // 首页是封面 → `# 标题`；章节页 `##`；独立 Slide `###`
        assert!(md.starts_with("# "), "首页应是 `# 标题`（封面）：\n{md}");
        assert!(md.contains("\n### "), "独立 Slide 应是 `### 标题`：\n{md}");
    }

    #[test]
    fn deck_outline_field_roundtrips_json() {
        let mut d = new_deck();
        d.outline = "# T\n\n## A\n- x\n".to_string();
        let json = serde_json::to_string(&d).unwrap();
        let back: Deck = serde_json::from_str(&json).unwrap();
        assert_eq!(back.outline, d.outline);
        // 空概要不写进 JSON（旧文件天然兼容）
        let mut e = new_deck();
        e.outline = String::new();
        let json2 = serde_json::to_string(&e).unwrap();
        assert!(!json2.contains("\"outline\":\""), "{json2}");
        // 超长被 validate 拒绝
        let mut big = new_deck();
        big.outline = "a".repeat(OUTLINE_MAX_CHARS + 1);
        assert!(validate(&big).iter().any(|e| e.contains("概要太长")));
    }

    #[test]
    fn ratio_switch_scales_frames() {
        // 16:9 → 4:3：内容等比缩到 0.8，宽度正好铺满 1024，高度 576 → 上下各留 96
        let mut d = new_deck();
        assert_eq!(d.ratio_label(), "16:9");
        let before = d.slides[0].elements[0].frame.clone();
        d.set_canvas(1024.0, 768.0);
        assert_eq!((d.meta.w, d.meta.h), (1024.0, 768.0));
        assert_eq!(d.ratio_label(), "4:3");
        let a = &d.slides[0].elements[0].frame;
        assert!((a.w - before.w * 0.8).abs() < 0.2, "宽度应 ×0.8: {a:?}");
        assert!((a.h - before.h * 0.8).abs() < 0.2, "高度应 ×0.8: {a:?}");
        assert!((a.x - before.x * 0.8).abs() < 0.3, "水平正好铺满，不留边: {a:?}");
        assert!((a.y - (before.y * 0.8 + 96.0)).abs() < 0.3, "垂直留边 96: {a:?}");
        // 所有元素都落在新画布内（保证适合不会裁内容）
        for el in &d.slides[0].elements {
            let f = &el.frame;
            assert!(
                f.x >= -0.01 && f.y >= -0.01 && f.x + f.w <= 1024.01 && f.y + f.h <= 768.01,
                "{} 越界: {f:?}",
                el.id
            );
        }
        assert_eq!(validate(&d), Vec::<String>::new());

        // 反复切换不会把字号磨到非法范围
        let mut d3 = new_deck();
        for _ in 0..8 {
            d3.set_canvas(1024.0, 768.0);
            d3.set_canvas(1280.0, 720.0);
        }
        assert_eq!(validate(&d3), Vec::<String>::new());
    }

    #[test]
    fn themes_json_base_covers_all_keys() {
        let t = themes();
        for (name, base) in [("dark", &t.base.dark), ("light", &t.base.light)] {
            for k in THEME_VAR_KEYS {
                assert!(base.vars.contains_key(k), "base.{name}.vars 缺 {k}");
            }
            assert!(!base.label.is_empty(), "base.{name}.label 为空");
            let c = base.colors();
            for (k, v) in [("bg", &c.bg), ("fg", &c.fg), ("accent", &c.accent), ("muted", &c.muted)] {
                assert!(!v.trim().is_empty(), "base.{name}.colors.{k} 为空");
            }
        }
        // 亮色是独立完整的一盘：deck 不写 theme.light 时也拿得到 4 色 + 6 变量
        let d = new_deck();
        assert!(d.theme.light.is_empty());
        let l = d.scheme("light").unwrap();
        assert_eq!(l.colors.bg.as_deref(), Some(t.base.light.colors.bg.as_str()));
        assert_eq!(l.colors.accent.as_deref(), Some(t.base.light.colors.accent.as_str()));
        for k in THEME_VAR_KEYS {
            assert!(l.vars.contains_key(k), "light 方案缺变量 {k}");
        }
        // dark：deck 的 theme.colors 覆盖 base.dark
        let dk = d.scheme("dark").unwrap();
        assert_eq!(dk.colors.bg.as_deref(), Some(d.theme.colors.bg.as_str()));
        for k in THEME_VAR_KEYS {
            assert!(dk.vars.contains_key(k), "dark 方案缺变量 {k}");
        }
    }

    #[test]
    fn motion_specs_present_and_dark_sweeps_left_to_right() {
        let d = new_deck();
        for id in ["dark", "light", "jbf-blue", "jbf-dark"] {
            let sch = d.scheme(id).unwrap();
            let m = sch.design.spec.motion.clone().unwrap_or_else(|| panic!("{id}: 缺 design.spec.motion"));
            assert!(m.enabled, "{id}: 默认应开启动效");
            assert!(!m.ease.is_empty(), "{id}: 缺 ease");
            assert_eq!(m.gates.len(), 4, "{id}: 四条闸门（reduce/print/offSlide/editing）");
            let g = m.glow.unwrap_or_else(|| panic!("{id}: 缺 glow"));
            assert!((4.0..=60.0).contains(&g.dur), "{id}: glow.dur 应在 4–60s（要缓慢）：{}", g.dur);
            assert!(g.color.starts_with("var(--"), "{id}: glow.color 必须走主题变量：{}", g.color);
            assert!(g.opacity > 0.0 && g.opacity <= 1.0, "{id}: opacity 越界 {}", g.opacity);
            assert!(g.blur >= 0.0 && g.blur <= 120.0, "{id}: blur 越界 {}", g.blur);
            let sp = g.speed.unwrap_or(0.0);
            assert!((10.0..=200.0).contains(&sp), "{id}: glow.speed 应是合理的 px/秒：{}", sp);
            assert!(g.from_x < g.to_x, "{id}: 应该从左往右扫：{} → {}", g.from_x, g.to_x);
        }
        // dark：光源从**左中**缓慢移到**右中**（垂直不动，贴着画面中线扫）
        let dark = d.scheme("dark").unwrap().design.spec.motion.unwrap().glow.unwrap();
        assert!(dark.from_x <= -20.0, "起点在左侧外：{}", dark.from_x);
        assert!(dark.to_x >= 60.0, "终点到右侧：{}", dark.to_x);
        assert!(
            (dark.from_y - dark.to_y).abs() < 0.01,
            "左中 → 右中：两端 y 必须相同（{} vs {}）",
            dark.from_y,
            dark.to_y
        );
        // 光斑层高 80%、translateY 10% → 光斑中心 ≈ 画面 50%（中线）
        let center = 0.0 + 0.80 * (dark.from_y / 100.0) + 0.80 / 2.0;
        assert!((center - 0.5).abs() < 0.05, "光斑中心应落在画面中线，实际 {center}");
        assert!(dark.dur >= 10.0, "要缓慢（>=10s）：{}", dark.dur);
    }

    #[test]
    fn motion_switch_defaults_on_and_can_be_turned_off() {
        let mut d = new_deck();
        assert!(d.theme.motion, "theme.motion 默认开");
        assert!(d.motion_on("dark") && d.motion_on("light") && d.motion_on("jbf-blue") && d.motion_on("jbf-dark"));
        // deck 级总开关：false → 所有方案都不动
        d.theme.motion = false;
        assert!(!d.motion_on("dark") && !d.motion_on("jbf-dark"));
        // 写进 JSON 能存能读（theme.motion 进 schema）
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("\"motion\":false"), "{json}");
        let back: Deck = serde_json::from_str(&json).unwrap();
        assert!(!back.theme.motion);
        // 老 deck 没有这个字段 → 落到 true（默认开）
        let old = r#"{"theme":{"mode":"dark"}}"#;
        let old: Deck = serde_json::from_str(old).unwrap();
        assert!(old.theme.motion, "缺字段应默认 true");
        // 主题级 enabled=false → 该方案不动，其它照旧
        let mut d2 = new_deck();
        d2.theme.schemes.insert(
            "quiet".into(),
            Scheme {
                label: "静默".into(),
                design: crate::model::DesignSpec {
                    spec: crate::model::DesignRules {
                        motion: Some(crate::model::DesignMotion { enabled: false, ..Default::default() }),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                ..Scheme::default()
            },
        );
        assert!(!d2.motion_on("quiet"));
        assert!(d2.motion_on("dark"));
    }

    #[test]
    fn design_specs_present_for_all_four_themes() {
        let d = new_deck();
        for id in ["dark", "light", "jbf-blue", "jbf-dark"] {
            let sch = d.scheme(id).unwrap_or_else(|| panic!("缺方案 {id}"));
            let g = &sch.design;
            assert!(g.principles.len() >= 3, "{id}: 设计原则少于 3 条");
            assert!(g.color.principles.len() >= 3, "{id}: 配色原则少于 3 条");
            assert!(g.color.chart.len() >= 6, "{id}: 图表色板少于 6 色");
            assert!(!g.color.area_max.is_empty(), "{id}: 缺 areaMax");
            for k in ["bg", "fg", "accent", "muted", "card", "line"] {
                assert!(g.color.usage.contains_key(k), "{id}: usage 缺 {k}");
            }
            for c in &g.color.chart {
                assert!(c.starts_with('#') && c.len() == 7, "{id}: 图表色 {c} 不是 #rrggbb");
            }
            assert!(!g.spec.canvas.is_empty(), "{id}: 缺 canvas");
            for k in ["style", "weight", "h1", "h2", "h3"] {
                assert!(g.spec.title.contains_key(k), "{id}: title 缺 {k}");
            }
            for k in ["size", "lineHeight", "maxCharsPerLine"] {
                assert!(g.spec.body.contains_key(k), "{id}: body 缺 {k}");
            }
            assert!(!g.spec.radius.is_empty() && !g.spec.spacing.is_empty(), "{id}: 缺 radius/spacing");
            assert!(g.spec.avoid.len() >= 3, "{id}: 禁用项少于 3 条");
        }
        // 4 套各不相同（不是复制粘贴）
        let ids = ["dark", "light", "jbf-blue", "jbf-dark"];
        let styles: Vec<String> = ids
            .iter()
            .map(|id| {
                d.scheme(id).unwrap().design.spec.title.get("style").and_then(|v| v.as_str()).unwrap_or("").to_string()
            })
            .collect();
        assert_eq!(styles, vec!["grad", "grad", "solid", "grad"], "只有 jbf-blue（京北方平面规范）是纯色标题");
        assert!(d.scheme("jbf-blue").unwrap().design.spec.shadow.get("card").map(|s| s == "none").unwrap_or(false));
    }

    #[test]
    fn schemes_builtin_and_defaults() {
        let d = new_deck();
        let ids: Vec<String> = d.scheme_list().into_iter().map(|(i, _, _)| i).collect();
        assert_eq!(ids, vec!["dark", "light", "jbf-blue", "jbf-dark"]);
        assert_eq!(d.default_scheme(), "dark");
        // 内置方案拿得到颜色
        let jb = d.scheme("jbf-blue").unwrap();
        assert_eq!(jb.colors.bg.as_deref(), Some("#FFFFFF"));
        assert_eq!(jb.colors.fg.as_deref(), Some("#0A308F"));
        assert!(jb.styles.contains_key("h1-grad"));
        // 设默认 → theme.mode 变化，且只在存在时生效
        let mut d2 = new_deck();
        assert!(d2.set_default_scheme("jbf-blue"));
        assert_eq!(d2.default_scheme(), "jbf-blue");
        assert!(!d2.set_default_scheme("nope"));
        // 编辑内置方案：自动克隆进 deck.schemes
        let d3 = &mut new_deck();
        {
            let sch = d3.ensure_scheme_mut("jbf-blue").unwrap();
            sch.styles.insert("card".into(), Default::default());
        }
        assert!(d3.theme.schemes.contains_key("jbf-blue"));
        assert_eq!(validate(d3), Vec::<String>::new());
    }

    #[test]
    fn scheme_validation_reports_bad_id_and_mode() {
        let mut d = new_deck();
        d.theme.schemes.insert(
            "Bad_ID".into(),
            Scheme { label: "x".into(), ..Scheme::default() },
        );
        d.theme.mode = "missing".into();
        let errs = validate(&d);
        assert!(errs.iter().any(|e| e.contains("scheme id")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("theme.mode")), "{errs:?}");
    }

    #[test]
    fn light_and_any_scheme_id_are_valid_modes() {
        // 「亮色」没写覆盖色也要可用（就是基准配色），mode 填它不能算错
        let mut d = new_deck();
        assert!(d.scheme("light").is_some());
        d.theme.mode = "light".into();
        assert_eq!(validate(&d), Vec::<String>::new());
        // 内置 / 自定义方案 id 也能当 mode
        d.theme.mode = "jbf-blue".into();
        assert_eq!(validate(&d), Vec::<String>::new());
        // 不存在的 id 要报错
        d.theme.mode = "nope".into();
        assert!(validate(&d).iter().any(|e| e.contains("theme.mode")));
    }

    #[test]
    fn version_is_string_and_legacy_int_still_loads() {
        let d = new_deck();
        assert_eq!(d.version, DECK_VERSION);
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("\"version\":\"0.1.0\""), "{json}");
        // 老文件里的整数 1 也收下（等价于当前版本）
        let legacy = json.replace("\"version\":\"0.1.0\"", "\"version\":1");
        let back: Deck = serde_json::from_str(&legacy).unwrap();
        assert_eq!(back.version, DECK_VERSION);
        // 缺字段 → 默认值
        let no_ver: Deck = serde_json::from_str("{}").unwrap();
        assert_eq!(no_ver.version, DECK_VERSION);
    }

    #[test]
    fn short_title_truncates_to_ten_chars() {
        let mut d = new_deck();
        d.slides[0].name = "案例：京北方 PPT 技能演示".into();
        let t = d.slides[0].short_title_max(10);
        assert_eq!(t.chars().count(), 10, "最多 10 个字: {t:?}");
        assert!(t.ends_with('…'), "{t:?}");
        assert_eq!(t, "案例：京北方 PPT…".chars().take(9).collect::<String>() + "…");
        // 恰好 10 个字不省略
        d.slides[0].name = "一二三四五六七八九十".into();
        assert_eq!(d.slides[0].short_title_max(10), "一二三四五六七八九十");
        // 11 个字 → 9 + …
        d.slides[0].name = "一二三四五六七八九十一".into();
        let t = d.slides[0].short_title_max(10);
        assert_eq!(t, "一二三四五六七八九…");
        // 没有 name 时退到首元素文本
        d.slides[0].name = "  ".into();
        let t = d.slides[0].short_title_max(10);
        assert!(t.chars().count() <= 10, "{t:?}");
    }

    #[test]
    fn step_mode_and_type_enums() {
        let mut d = new_deck();
        d.slides[0].step_mode = "zoom".into();   // 非法
        d.slides[0].kind = "banner".into();       // 非法
        let errs = validate(&d).join("；");
        assert!(errs.contains("stepMode"), "{errs}");
        assert!(errs.contains("type"), "{errs}");
    }
}
