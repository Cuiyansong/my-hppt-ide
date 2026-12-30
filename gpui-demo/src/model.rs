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
    #[serde(default = "default_version")]
    pub version: u32,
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
}

impl Default for Scheme {
    fn default() -> Self {
        Scheme {
            label: String::new(),
            colors: SchemeColors::default(),
            fonts: SchemeFonts::default(),
            vars: std::collections::BTreeMap::new(),
            styles: std::collections::BTreeMap::new(),
        }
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
}

fn d_tbl_size() -> f32 {
    15.0
}

// ───────────────────────────── 默认值 ─────────────────────────────

fn default_version() -> u32 {
    1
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
fn c_bg() -> String {
    "#0f172a".into()
}
fn c_fg() -> String {
    "#e2e8f0".into()
}
fn c_accent() -> String {
    "#38bdf8".into()
}
fn c_muted() -> String {
    "#94a3b8".into()
}
fn f_sans() -> String {
    r#"system-ui, -apple-system, "PingFang SC", sans-serif"#.into()
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            version: 1,
            meta: Meta::default(),
            theme: Theme::default(),
            css: String::new(),
            js: String::new(),
            styles: std::collections::BTreeMap::new(),
            chrome: Chrome::default(),
            transition: Transition::default(),
            autoplay: Autoplay::default(),
            outline: String::new(),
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
            vars: std::collections::BTreeMap::new(),
            mode: d_theme_mode(),
            remember: true,
            schemes: std::collections::BTreeMap::new(),
        }
    }
}

/// 内置「科技蓝白」方案（参考京北方 JBF PPT 规范：白底 + 深蓝主色 #0A308F + 微软雅黑 + 平面卡片）
fn scheme_jbf_blue() -> Scheme {
    let mut vars = std::collections::BTreeMap::new();
    for (k, v) in [
        ("card", "#EBF2FF"),
        ("card-solid", "#FFFFFF"),
        ("line", "rgba(10, 48, 143, .18)"),
        ("shadow", "0 10px 30px rgba(10, 48, 143, .12)"),
        ("hl-bg", "rgba(10, 48, 143, .08)"),
        ("hl-line", "rgba(10, 48, 143, .35)"),
        ("violet", "#982AC4"),
        ("glow-1", "rgba(54, 96, 222, .12)"),
        ("glow-2", "rgba(152, 42, 196, .10)"),
        ("scrim", "rgba(10, 48, 143, .86)"),
        ("amber", "#B45309"),
        ("mint", "#047857"),
        ("rose", "#BE123C"),
    ] {
        vars.insert(k.to_string(), v.to_string());
    }
    let mut styles: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        Default::default();
    let mut put = |class: &str, decls: &[(&str, &str)]| {
        let mut m = std::collections::BTreeMap::new();
        for (k, v) in decls {
            m.insert(k.to_string(), v.to_string());
        }
        styles.insert(class.to_string(), m);
    };
    // 标题：JBF 不用渐变字，改成纯色深蓝
    put(
        "h1-grad",
        &[
            ("background", "none"),
            ("color", "var(--fg)"),
            ("-webkit-text-fill-color", "currentColor"),
            ("background-clip", "border-box"),
            ("-webkit-background-clip", "border-box"),
        ],
    );
    // 卡片：平面（去毛玻璃 / 去大圆角 / 去投影），浅蓝底 + 细边框
    put(
        "card",
        &[
            ("backdrop-filter", "none"),
            ("-webkit-backdrop-filter", "none"),
            ("border-radius", "6px"),
            ("box-shadow", "none"),
            ("background", "var(--card)"),
        ],
    );
    put("badge", &[("border-radius", "4px")]);
    put("tag", &[("border-radius", "999px")]);
    put("h2", &[("font-weight", "800"), ("letter-spacing", ".02em")]);
    Scheme {
        label: "科技蓝白".into(),
        colors: SchemeColors {
            bg: Some("#FFFFFF".into()),
            fg: Some("#0A308F".into()),
            accent: Some("#3660DE".into()),
            muted: Some("#595959".into()),
        },
        fonts: SchemeFonts {
            heading: Some("\"Microsoft YaHei\", \"PingFang SC\", system-ui, sans-serif".into()),
            body: Some("\"Microsoft YaHei\", \"PingFang SC\", system-ui, sans-serif".into()),
        },
        vars,
        styles,
    }
}

/// 内置「科技深蓝」方案（深底 + 亮蓝强调，保留渐变标题）
fn scheme_jbf_dark() -> Scheme {
    let mut vars = std::collections::BTreeMap::new();
    for (k, v) in [
        ("card", "rgba(13, 32, 71, .78)"),
        ("card-solid", "#0D2047"),
        ("line", "rgba(76, 141, 255, .22)"),
        ("shadow", "0 18px 50px rgba(0, 0, 0, .45)"),
        ("hl-bg", "rgba(76, 141, 255, .12)"),
        ("hl-line", "rgba(76, 141, 255, .45)"),
        ("violet", "#8B5CF6"),
        ("glow-1", "rgba(76, 141, 255, .18)"),
        ("glow-2", "rgba(139, 92, 246, .14)"),
        ("scrim", "rgba(3, 10, 26, .86)"),
    ] {
        vars.insert(k.to_string(), v.to_string());
    }
    let mut styles: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        Default::default();
    let mut card = std::collections::BTreeMap::new();
    card.insert("border-radius".to_string(), "10px".to_string());
    styles.insert("card".to_string(), card);
    Scheme {
        label: "科技深蓝".into(),
        colors: SchemeColors {
            bg: Some("#06122E".into()),
            fg: Some("#E8F0FF".into()),
            accent: Some("#4C8DFF".into()),
            muted: Some("#93A4C4".into()),
        },
        fonts: SchemeFonts {
            heading: Some("\"Microsoft YaHei\", \"PingFang SC\", system-ui, sans-serif".into()),
            body: Some("\"Microsoft YaHei\", \"PingFang SC\", system-ui, sans-serif".into()),
        },
        vars,
        styles,
    }
}

/// 内置方案表（`dark` / `light` 由 deck 自己的 theme 派生，不在这里）
pub fn builtin_schemes() -> std::collections::BTreeMap<String, Scheme> {
    let mut m = std::collections::BTreeMap::new();
    m.insert("jbf-blue".to_string(), scheme_jbf_blue());
    m.insert("jbf-dark".to_string(), scheme_jbf_dark());
    m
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
                    foldable: None,
                    states: None,
                    transition: None,
                    props: Props::Shape {
                        fill: "var(--accent)".into(),
                        radius: 4.0,
                    },
                },
                text(1, title, frame(96.0, 240.0, 800.0, 120.0), 64.0, 700, "var(--fg)", "left"),
                text(2, body, frame(96.0, 392.0, 800.0, 80.0), 26.0, 400, "var(--muted)", "left"),
            ],
            3,
        ),
        "closing" => (
            vec![
                text(1, title, frame(96.0, 300.0, 1088.0, 140.0), 56.0, 700, "var(--fg)", "center"),
                text(2, body, frame(96.0, 456.0, 1088.0, 60.0), 24.0, 400, "var(--muted)", "center"),
            ],
            3,
        ),
        // content（默认）
        _ => (
            vec![
                text(1, title, frame(96.0, 72.0, 1088.0, 84.0), 40.0, 700, "var(--fg)", "left"),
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
        let mut out: Vec<(String, String, bool)> = vec![
            ("dark".into(), "暗色".into(), false),
            ("light".into(), "亮色".into(), false),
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

    /// 取某个方案的定义（先查 deck 自定义，再查内置；`dark`/`light` 由 theme 派生）
    pub fn scheme(&self, id: &str) -> Option<Scheme> {
        if let Some(s) = self.theme.schemes.get(id) {
            return Some(s.clone());
        }
        if let Some(s) = builtin_schemes().get(id) {
            return Some(s.clone());
        }
        match id {
            "dark" => Some(Scheme {
                label: "暗色".into(),
                ..Scheme::default()
            }),
            "light" => {
                // 「亮色」是内置方案，永远可用；没写覆盖色时就是基准配色（等同 dark）
                let l = &self.theme.light;
                Some(Scheme {
                    label: "亮色".into(),
                    colors: SchemeColors {
                        bg: l.bg.clone(),
                        fg: l.fg.clone(),
                        accent: l.accent.clone(),
                        muted: l.muted.clone(),
                    },
                    vars: l.vars.clone(),
                    ..Scheme::default()
                })
            }
            _ => None,
        }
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
            let base = self.scheme(id)?;
            self.theme.schemes.insert(id.to_string(), base);
        }
        self.theme.schemes.get_mut(id)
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
    "# 未命名演示\n\n一句话说明这次分享的主题。\n\n## 第一页标题\n\n- 要点一\n- 要点二\n\n## 第二页标题\n\n- 要点一\n- 要点二\n"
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
pub fn slides_from_markdown(text: &str) -> Vec<Slide> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let t = line.trim_end();
        let trimmed = t.trim_start();
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            let title = trimmed[hashes..].trim().to_string();
            out.push((title, Vec::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push(t.to_string());
        }
    }

    out.into_iter()
        .enumerate()
        .map(|(i, (title, body))| {
            // 删掉首尾空行；连续的列表/段落保留换行
            let mut lines: Vec<String> = body;
            while lines.first().map(|l| l.trim().is_empty()).unwrap_or(false) {
                lines.remove(0);
            }
            while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
                lines.pop();
            }
            let body_text = lines.join("\n");
            let id = format!("s{}", i + 1);
            make_slide("content", &id, &title, &body_text)
        })
        .collect()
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
pub fn outline_from_deck(deck: &Deck) -> String {
    let mut out = String::new();
    for (i, slide) in deck.slides.iter().enumerate() {
        let name = slide.short_title_max(40);
        let name = if name.is_empty() || name == "(无标题)" {
            format!("第 {} 页", i + 1)
        } else {
            name
        };
        out.push_str(&format!("## {name}\n\n"));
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
                } else if !deck.styles.contains_key(c) {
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
            foldable: None,
            states: None,
            transition: None,
        });
        assert!(validate(&d).join("；").contains("列数不一致"));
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
        // 模板本身就能导出 3 页
        assert_eq!(outline_heading_count(tpl), 3);
        assert_eq!(slides_from_markdown(tpl).len(), 3);
        assert_eq!(outline_first_title(tpl).as_deref(), Some("未命名演示"));
        // 没有标题 / 标题没空格 → 不算
        assert_eq!(outline_heading_count("就是一段话\n#没有空格"), 0);
        assert_eq!(outline_first_title("没有标题"), None);
        // 四级标题不算页，与 slides_from_markdown 一致
        assert_eq!(outline_heading_count("# A\n#### 不算\n### C"), 2);
    }

    #[test]
    fn markdown_import_splits_by_heading() {
        let md = "# 第一章\n\n正文 A\n第二行\n\n## 第二章\n内容 B\n### 小节 C\n";
        let slides = slides_from_markdown(md);
        assert_eq!(slides.len(), 3);
        assert_eq!(slides[0].text_nth(0), "第一章");
        assert_eq!(slides[0].text_nth(1), "正文 A\n第二行");
        assert_eq!(slides[1].text_nth(0), "第二章");
        assert_eq!(slides[1].text_nth(1), "内容 B");
        assert_eq!(slides[2].text_nth(0), "小节 C");
        assert_eq!(slides[2].text_nth(1), "");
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
        assert_eq!(st.pages, 3, "模板 3 页");
        assert_eq!(st.bullets, 4, "模板 4 条要点");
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
        // 每行都能被重新解析成要点 → 至少包含每页的文本
        assert!(md.starts_with("## "), "每页一个 `## 标题`：\n{md}");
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
