//! 磁盘读写：工程文件（`*.hppt.json`）与导出产物（同目录 `<名字>.html`）。
//!
//! 路径不再写死：启动参数 / 文件选择器决定当前工程路径，保存与导出都跟着它走。

use crate::model::{self, Deck};
use std::fs;
use std::path::{Path, PathBuf};

/// 没指定路径时的默认工程：`<cwd>/decks/deck.hppt.json`
pub fn default_deck_path() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // 双击 .app / `open` 启动时 cwd 是 `/`（不可写）→ 落到 ~/Documents/decks/deck.hppt.json
    let base = if cwd == Path::new("/") {
        std::env::var("HOME")
            .map(|h| PathBuf::from(h).join("Documents"))
            .unwrap_or(cwd)
    } else {
        cwd
    };
    base.join("decks").join("deck.hppt.json")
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

/// 一条大模型配置档案（名字 + 配置本体）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AiProfile {
    pub name: String,
    #[serde(flatten)]
    pub config: AiConfig,
}

/// `config.json` 的内容：**多个**大模型配置 + 指定其中一个生效。
///
/// 旧版文件是扁平的单个 `AiConfig`（没有 `profiles` 键）—— `load_store()` 会自动包成
/// 名叫「默认」的一条，所以旧配置不用手工迁移。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AiStore {
    pub profiles: Vec<AiProfile>,
    /// 生效的配置名（找不到就退回第一条）
    pub active: String,
}

impl Default for AiStore {
    fn default() -> Self {
        Self {
            profiles: vec![AiProfile { name: DEFAULT_PROFILE_NAME.to_string(), config: AiConfig::default() }],
            active: DEFAULT_PROFILE_NAME.to_string(),
        }
    }
}

pub const DEFAULT_PROFILE_NAME: &str = "默认";

impl AiStore {
    /// 生效配置的下标（名字对不上 / 列表空 → 0）
    pub fn active_index(&self) -> usize {
        self.profiles.iter().position(|p| p.name == self.active).unwrap_or(0)
    }

    /// 生效的配置（列表空时给一份默认值）—— 发送请求用的是这一份
    pub fn active(&self) -> &AiConfig {
        static FALLBACK: std::sync::OnceLock<AiConfig> = std::sync::OnceLock::new();
        match self.profiles.get(self.active_index()) {
            Some(p) => &p.config,
            None => FALLBACK.get_or_init(AiConfig::default),
        }
    }

    /// 生效配置的可写引用（列表空时先补一条默认的）
    pub fn active_mut(&mut self) -> &mut AiConfig {
        if self.profiles.is_empty() {
            self.profiles.push(AiProfile {
                name: DEFAULT_PROFILE_NAME.to_string(),
                config: AiConfig::default(),
            });
            self.active = DEFAULT_PROFILE_NAME.to_string();
        }
        let i = self.active_index();
        self.active = self.profiles[i].name.clone();
        &mut self.profiles[i].config
    }

    /// 生效配置的名字
    pub fn active_name(&self) -> String {
        self.profiles
            .get(self.active_index())
            .map(|p| p.name.clone())
            .unwrap_or_else(|| DEFAULT_PROFILE_NAME.to_string())
    }

    /// 切换生效配置；名字不存在返回 false
    pub fn set_active(&mut self, name: &str) -> bool {
        if self.profiles.iter().any(|p| p.name == name) {
            self.active = name.to_string();
            true
        } else {
            false
        }
    }

    /// 不重名的配置名：`配置 2`、`配置 3` …
    pub fn unique_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "配置" } else { base };
        if !self.profiles.iter().any(|p| p.name == base) {
            return base.to_string();
        }
        for n in 2..1000 {
            let cand = format!("{base} {n}");
            if !self.profiles.iter().any(|p| p.name == cand) {
                return cand;
            }
        }
        format!("{base} {}", self.profiles.len() + 1)
    }

    /// 新建配置（从 `from` 复制一份），并设为生效；返回新配置名
    pub fn add_copy(&mut self, from: &AiConfig, name_hint: &str) -> String {
        let name = self.unique_name(name_hint);
        self.profiles.push(AiProfile { name: name.clone(), config: from.clone() });
        self.active = name.clone();
        name
    }

    /// 删除配置（至少保留一条；删掉的是生效那条 → 生效切到第一条）
    pub fn remove(&mut self, name: &str) -> bool {
        if self.profiles.len() <= 1 {
            return false;
        }
        let Some(i) = self.profiles.iter().position(|p| p.name == name) else {
            return false;
        };
        self.profiles.remove(i);
        if self.active == name {
            self.active = self.profiles[0].name.clone();
        }
        true
    }

    /// 把生效名修到合法值（列表空 → 补默认那条）
    pub fn ensure(&mut self) {
        if self.profiles.is_empty() {
            *self = AiStore::default();
            return;
        }
        if !self.profiles.iter().any(|p| p.name == self.active) {
            self.active = self.profiles[0].name.clone();
        }
    }
}

/// 把任意 config.json 文本解成 `AiStore`：
/// - 有 `profiles` → 新的多配置格式；
/// - 否则当旧的扁平 `AiConfig`（包成「默认」一条，生效的也是它）；
/// - 都解不出来 → 默认值。
pub fn parse_store(raw: &str) -> AiStore {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) {
        if v.get("profiles").map(|p| p.is_array()).unwrap_or(false) {
            if let Ok(mut s) = serde_json::from_str::<AiStore>(raw) {
                s.ensure();
                return s;
            }
        }
    }
    match serde_json::from_str::<AiConfig>(raw) {
        Ok(cfg) => AiStore {
            profiles: vec![AiProfile { name: DEFAULT_PROFILE_NAME.to_string(), config: cfg }],
            active: DEFAULT_PROFILE_NAME.to_string(),
        },
        Err(_) => AiStore::default(),
    }
}

/// 从指定文件读多档案配置（测试用；文件不存在 / 解析失败 → 默认值）
pub fn load_store_from(path: &Path) -> AiStore {
    match fs::read_to_string(path) {
        Ok(raw) => parse_store(&raw),
        Err(_) => AiStore::default(),
    }
}

/// 把多档案配置写到指定文件（权限 600；测试用）
pub fn save_store_to(s: &AiStore, path: &Path) -> Result<PathBuf, String> {
    let json = serde_json::to_string_pretty(s).map_err(|e| format!("序列化失败：{e}"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    fs::write(path, json + "\n").map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(path.to_path_buf())
}

/// 读配置（多档案版）：文件不存在 / 解析失败 → 默认值（不报错，界面能正常用）
pub fn load_store() -> AiStore {
    let path = config_path();
    if path.exists() {
        return load_store_from(&path);
    }
    if let Some(old) = legacy_config_path() {
        if let Ok(raw) = fs::read_to_string(&old) {
            let s = parse_store(&raw);
            let _ = save_store(&s); // 迁移：写到用户目录（仓库里那份请手动删掉）
            return s;
        }
    }
    AiStore::default()
}

/// 写配置（多档案版）到用户目录；文件权限 600（里面有 API Key）
pub fn save_store(s: &AiStore) -> Result<PathBuf, String> {
    save_store_to(s, &config_path())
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

/// 配置文件路径：**用户目录**下的 `.hppt-ide/config.json`（刻意不放进仓库）
///
/// - 优先 `$HPPT_CONFIG`（测试 / 临时切换用）；
/// - 否则 `$HOME/.hppt-ide/config.json`。
///
/// 里面有 API Key，放进仓库会随代码一起发布 → 永远落在仓库外。
pub fn config_path() -> PathBuf {
    if let Ok(p) = std::env::var("HPPT_CONFIG") {
        let p = p.trim();
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".hppt-ide").join("config.json")
}

/// 旧位置（仓库里 `src/.hppt-ide/config.json`）的配置，只用于一次性迁移到用户目录
fn legacy_config_path() -> Option<PathBuf> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(".hppt-ide")
        .join("config.json");
    p.exists().then_some(p)
}



#[cfg(test)]
mod store_tests {
    use super::*;

    fn tmp_cfg() -> PathBuf {
        let p = std::env::temp_dir().join(format!("hppt-cfg-{}.json", std::process::id()));
        p
    }

    #[test]
    fn store_has_profiles_and_switches_active() {
        let mut s = AiStore::default();
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.active_name(), "默认");
        assert_eq!(s.active().model, AiConfig::default().model);

        // 改生效配置 → 只有它变
        s.active_mut().model = "m-1".into();
        s.active_mut().api_key = "k-1".into();

        // 新建（复制当前）→ 自动生效，名字不重
        let cur = s.active().clone();
        let n2 = s.add_copy(&cur, "配置");
        assert_eq!(n2, "配置");
        assert_eq!(s.active_name(), "配置");
        s.active_mut().model = "m-2".into();
        assert_eq!(s.profiles.len(), 2);
        assert_eq!(s.profiles[0].config.model, "m-1", "第一条没被动过");
        assert_eq!(s.active().model, "m-2");

        // 再建一条 → 自动编号
        let cur = s.active().clone();
        assert_eq!(s.add_copy(&cur, "配置"), "配置 2");
        assert_eq!(s.unique_name("配置"), "配置 3");

        // 切回第一条
        assert!(s.set_active("默认"));
        assert_eq!(s.active().model, "m-1");
        assert!(!s.set_active("不存在"), "名字不存在 → false");
        assert_eq!(s.active_name(), "默认");

        // 删除：生效那条被删 → 生效切到第一条；只剩一条时删不掉
        s.set_active("配置 2");
        assert!(s.remove("配置 2"));
        assert_eq!(s.active_name(), "默认");
        assert!(s.remove("配置"));
        assert!(!s.remove("默认"), "至少要留一条");
        assert_eq!(s.profiles.len(), 1);
    }

    #[test]
    fn store_parses_legacy_flat_config() {
        // 旧版 config.json（扁平单个 AiConfig）→ 包成「默认」一条
        let old = r#"{"base_url":"http://x/v1","api_key":"k","model":"m","system_prompt":"s"}"#;
        let s = parse_store(old);
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].name, "默认");
        assert_eq!(s.active_name(), "默认");
        assert_eq!(s.active().base_url, "http://x/v1");
        assert_eq!(s.active().model, "m");
        assert_eq!(s.active().outline_prompt, DEFAULT_OUTLINE_PROMPT, "缺的字段落到默认");
        // 新格式读回来一致
        let mut s2 = s.clone();
        s2.add_copy(&s.active().clone(), "备用");
        let json = serde_json::to_string(&s2).unwrap();
        let back = parse_store(&json);
        assert_eq!(back.profiles.len(), 2);
        assert_eq!(back.active_name(), "备用");
        assert_eq!(back.profiles[0].name, "默认");
        // active 指向不存在的名字 → ensure 修到第一条
        let broken = r#"{"profiles":[{"name":"A","model":"a"}],"active":"没有这个"}"#;
        let s3 = parse_store(broken);
        assert_eq!(s3.active_name(), "A");
        // 垃圾内容 → 默认值，不 panic
        let s4 = parse_store("不是 JSON");
        assert_eq!(s4.profiles.len(), 1);
        assert_eq!(s4.active_name(), "默认");
        // 空的 profiles → ensure 补默认那条
        let s5 = parse_store(r#"{"profiles":[],"active":""}"#);
        assert_eq!(s5.profiles.len(), 1);
        assert_eq!(s5.active_name(), "默认");
    }

    #[test]
    fn store_saves_and_loads_via_config_path() {
        let path = tmp_cfg();
        let mut s = AiStore::default();
        s.active_mut().api_key = "sk-test".into();
        let n = s.add_copy(&s.active().clone(), "备用");
        s.active_mut().model = "m-备用".into();
        save_store_to(&s, &path).expect("save");
        let back = load_store_from(&path);
        assert_eq!(back.profiles.len(), 2);
        assert_eq!(back.active_name(), n);
        assert_eq!(back.active().model, "m-备用");
        assert_eq!(back.profiles[0].config.api_key, "sk-test", "API Key 留在各档案里");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "含 API Key，权限应是 600");
        }
        let _ = std::fs::remove_file(&path);
    }
}
