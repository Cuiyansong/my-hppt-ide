//! 磁盘读写：工程文件（`*.hppt.json`）与导出产物（同目录 `<名字>.html`）。
//!
//! 路径不再写死：启动参数 / 文件选择器决定当前工程路径，保存与导出都跟着它走。

use crate::model::{self, Deck};
use std::fs;
use std::path::{Path, PathBuf};

/// 没指定路径时的默认工程：`<cwd>/decks/deck.hppt.json`
pub fn default_deck_path() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("decks")
        .join("deck.hppt.json")
}

/// 导出产物路径：同目录、去掉 `.hppt` 后缀、扩展名 `.html`
/// 例：`bench/reference.hppt.json` → `bench/reference.html`；`decks/deck.hppt.json` → `decks/deck.html`
pub fn export_path_for(deck_path: &Path) -> PathBuf {
    let stem = deck_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("deck");
    let name = stem.strip_suffix(".hppt").unwrap_or(stem);
    deck_path.with_file_name(format!("{name}.html"))
}

/// 把命令行参数解析成工程路径：
///   `demo`                     → 默认 `decks/deck.hppt.json`
///   `demo path/to/x.hppt.json` → 用这个文件
///   `demo some/dir`            → `some/dir/deck.hppt.json`
pub fn resolve_start_path(arg: Option<String>) -> PathBuf {
    match arg {
        None => default_deck_path(),
        Some(a) => {
            let p = PathBuf::from(&a);
            if p.is_dir() {
                p.join("deck.hppt.json")
            } else {
                p
            }
        }
    }
}

fn write(path: &Path, content: &str) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    fs::write(path, content).map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
    Ok(path.to_path_buf())
}

pub fn save_deck_to(deck: &Deck, path: &Path) -> Result<PathBuf, String> {
    let json = serde_json::to_string_pretty(deck).map_err(|e| format!("序列化失败：{e}"))?;
    write(path, &(json + "\n"))
}

pub fn save_export_to(html: &str, path: &Path) -> Result<PathBuf, String> {
    write(path, html)
}

/// 写纯文本（概要 `.md` 落盘用；目录不存在会自动建）
pub fn save_text_to(text: &str, path: &Path) -> Result<PathBuf, String> {
    write(path, text)
}

/// 读取工程文件。`Ok(None)` = 文件不存在（还没保存过）。
/// 模型校验不通过时返回 Err（不让坏数据静默进内存）。
pub fn load_from(path: &Path) -> Result<Option<Deck>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    let deck: Deck =
        serde_json::from_str(&raw).map_err(|e| format!("解析 {} 失败：{e}", path.display()))?;
    let errs = model::validate(&deck);
    if !errs.is_empty() {
        return Err(format!("工程文件校验未通过：{}", errs.join("；")));
    }
    Ok(Some(deck))
}


// ───────────────────────────── 大模型配置 ─────────────────────────────

/// 大模型（OpenAI 兼容 `/chat/completions`）配置
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AiConfig {
    /// 接口地址，例：`https://api.openai.com/v1`（后面自动拼 `/chat/completions`）
    pub base_url: String,
    /// API Key（存明文，文件权限 600；别提交进 git）
    pub api_key: String,
    /// 模型名，例：`gpt-4o-mini` / `deepseek-chat`
    pub model: String,
    /// 系统提示词（可选，全局兜底）
    pub system_prompt: String,
    /// 概要提示词：① 阶段专用，指导模型怎么润色 Markdown 概要
    /// （机器协议 `OUTLINE_GUIDE` 仍然由程序追加，这里只放「怎么写得更好」）
    pub outline_prompt: String,
    /// 工程提示词：② 阶段专用，指导模型按 schema 美化布局 / 颜色 / 样式 / 交互
    /// （机器协议 `OPS_GUIDE` 仍然由程序追加）
    pub deck_prompt: String,
}

/// 默认系统提示词：全局兜底（两个阶段都带）
pub const DEFAULT_SYSTEM_PROMPT: &str =
    "你是 my-hppt-ide（HTML 幻灯片编辑器）里的助手，回答尽量简短、可执行。";

/// 默认概要提示词：润色 Markdown 概要
pub const DEFAULT_OUTLINE_PROMPT: &str = "你是资深演示顾问，负责润色 Markdown 概要：把口语化、啰嗦的表达改写成清晰有力的标题与要点；保持原有层级与顺序。\n层级与版式（按它写，生成出来的工程才对）：\n- `# 主标题`：只用于**首页（封面）**与**尾页**。首页紧跟 `kicker`（小标签，如 `技术分享 · 2026`）+ `> 副标题`（一句话说明讲什么）+ 0–3 条 `- 标签`（部门 / 场合 / 日期）；尾页写 `# THANKS` + `> 感谢观看`。\n- `## 章节名`：**章节页**（自动生成大号序号 01/02… + 章节标题 + 标签）。可跟 `> 一句导语` 和 0–3 条 `- 标签`。\n- `### 页标题`：**该章节下的独立 Slide**（每页一个主题），下面每行 `- 要点` 一条；标题写结论句，不要名词堆叠。\n- 主标题样式匹配：只有 `#` 是主标题，会自动套当前主题的主标题样式（渐变还是纯色由主题 titleStyle 决定，渐变端点也取自主题变量），**不要在概要里写颜色 / 渐变 / 字号**；`##` 章节标题与 `###` 页标题都是纯色标题。除首页/尾页外不要用 `#`，别把内容页写成 `#`。\n内容多时的处理（重要）：\n- **不要压缩、不要总结、不要凑字数限制**。信息多就按主题拆成**更多 `###` 独立 Slide**（必要时多分 `##` 章节），把要点写完整、写具体，宁可页数多也不要挤在一页里或删掉细节。\n- 一页只讲一件事；一页要点超过 6 条或单条超过 40 字，就拆成两页。\n- 只有用户明确要求「精简 / 浓缩 / 控制在 N 页」时，才做概括与合并。\n其他：缺首页或尾页就补上；不要编造数据与来源，用户没给的信息不要补事实。";

/// 默认工程提示词：按 schema 美化幻灯片
pub const DEFAULT_DECK_PROMPT: &str = "你是 HTML 幻灯片设计顾问，按 deck schema 美化当前工程。\n\n【优先级】上下文里的【当前主题】段（设计原则 / 配色原则 / PPT 设计规范 / 禁用项）优先级最高：本提示词与它冲突时一律以主题为准；下面各条只是主题没规定时的通用兜底，主题给了具体值就照主题的值来。\n\n通用兜底（主题没写才用）：\n- 版式：留白优先，每页元素 ≤6 个；页边距 / 栅格 / 间距跟主题的 spacing，未给则 64px 边距 + 8 的倍数栅格。\n- 字号：跟主题的标题 / 正文字号梯度，未给则标题 40–48px、正文 18px、行高 1.5；一页不超过 3 种字号。\n- 颜色：只用 CSS 变量（var(--bg / --fg / --muted / --accent / --card / --line / --violet) 或方案已定义的 vars），不写死十六进制；强调色面积守住主题的 areaMax；图表按主题「图表色板」的顺序取色。\n- 特效：不凭喜好堆特效 —— 主题允许的（渐变标题 / 毛玻璃 / 投影）按主题给出的值用，主题禁用的绝不加。\n- 表达：重点用命名样式类（h1–h5 / card / badge / tag）与间距表达，而不是给每个元素堆行内特效。\n- 交互：只用 schema 支持的 action / foldable / states / step。\n- 只输出 schema 允许的键，改稿只通过 ops；不要修改 src/assets/themes.all.json，也不要在 deck 里复述主题的设计原则。";

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            base_url: "http://coder.devops.northking.net/v1".into(),
            api_key: String::new(), // 由用户在「配置 → 大模型配置…」里自己填
            model: "deepseek-v4.1-flash-1017".into(),
            system_prompt: DEFAULT_SYSTEM_PROMPT.into(),
            outline_prompt: DEFAULT_OUTLINE_PROMPT.into(),
            deck_prompt: DEFAULT_DECK_PROMPT.into(),
        }
    }
}

/// 把密钥打码：保留头尾各 4 位，中间一律 `*`；空 → 「未设置」。
///
/// 界面**永远只显示这个串**，真 Key 不进任何输入框，所以复制不出来。
pub fn mask_secret(s: &str) -> String {
    let t = s.trim();
    if t.is_empty() {
        return "未设置".into();
    }
    let chars: Vec<char> = t.chars().collect();
    let n = chars.len();
    if n <= 8 {
        return "*".repeat(n);
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[n - 4..].iter().collect();
    format!("{head}********{tail}")
}

/// 配置文件路径：**工程目录**下的 `.hppt-ide/config.json`
///
/// - 优先 `$HPPT_CONFIG`（测试 / 临时切换用）；
/// - 否则 `gpui-demo/.hppt-ide/config.json` —— 用 `CARGO_MANIFEST_DIR`（编译期工程目录），
///   不管从哪个 cwd 启动都指向同一份，跟着仓库走（可以进 git，换机器带一条就够）。
pub fn config_path() -> PathBuf {
    if let Ok(p) = std::env::var("HPPT_CONFIG") {
        let p = p.trim();
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(".hppt-ide")
        .join("config.json")
}

/// 旧位置（用户目录）的配置，只用于一次性迁移
fn legacy_config_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let p = PathBuf::from(home).join(".hppt-ide").join("config.json");
    p.exists().then_some(p)
}

/// 读配置：文件不存在 / 解析失败 → 默认值（不报错，界面能正常用）
///
/// 工程目录里还没配置、但用户目录里有一份旧的（旧版本存的）→ 读旧的并**搬到工程目录**，
/// 免得已有的 API Key / 提示词丢掉。
pub fn load_config() -> AiConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        return serde_json::from_str(&raw).unwrap_or_default();
    }
    if let Some(old) = legacy_config_path() {
        if let Ok(raw) = fs::read_to_string(&old) {
            if let Ok(cfg) = serde_json::from_str::<AiConfig>(&raw) {
                let _ = save_config(&cfg); // 迁移：写到工程目录（失败也要紧，内存里已读到）
                return cfg;
            }
        }
    }
    AiConfig::default()
}

/// 写配置到工程目录（目录自动建；文件权限 600：里面有 API Key）
pub fn save_config(cfg: &AiConfig) -> Result<PathBuf, String> {
    let path = config_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化失败：{e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    fs::write(&path, json + "\n").map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}
