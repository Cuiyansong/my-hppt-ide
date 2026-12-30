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
pub const DEFAULT_OUTLINE_PROMPT: &str = "你是资深演示顾问，负责润色 Markdown 概要：把口语化、啰嗦的表达改写成简洁有力的页标题与要点；每页 3–5 条要点，每条尽量不超过 20 字；保持原有 `#` / `##` / `###` 层级与顺序；不要编造数据与来源，用户没给的信息不要补事实。";

/// 默认工程提示词：按 schema 美化幻灯片
pub const DEFAULT_DECK_PROMPT: &str = "你是 HTML 幻灯片设计顾问，按 deck schema 美化当前工程：对齐 96px 页边距与 8 的倍数栅格；每页元素控制在 6 个以内、留白优先；标题 40–64px、正文 24–28px；颜色只用 theme 里的变量（var(--fg) / var(--muted) / var(--accent)），不写死十六进制；强调用命名样式类与间距而不是堆特效；交互只用 schema 支持的 action / foldable / states / step。";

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
