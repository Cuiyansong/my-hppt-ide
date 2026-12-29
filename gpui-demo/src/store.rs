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
    /// 系统提示词（可选）
    pub system_prompt: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            base_url: "http://coder.devops.northking.net/v1".into(),
            api_key: String::new(), // 由用户在「配置 → 大模型配置…」里自己填
            model: "deepseek-v4.1-flash-1017".into(),
            system_prompt: "你是 my-hppt-ide（HTML 幻灯片编辑器）里的助手，回答尽量简短、可执行。".into(),
        }
    }
}

/// 配置文件路径：`$HOME/.hppt-ide/config.json`
pub fn config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".hppt-ide").join("config.json")
}

/// 读配置：文件不存在 / 解析失败 → 默认值（不报错，界面能正常用）
pub fn load_config() -> AiConfig {
    let path = config_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AiConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// 写配置（目录自动建，文件权限 600：里面有 API Key）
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
