//! my-hppt-ide · Phase 1：数据闭环
//!
//! 左：幻灯片列表（新建 / 删除 / 切换）
//! 中：WebView 预览（渲染与导出共用同一个渲染器）
//! 右：AI Chat 面板（旧的属性面板已从 UI 上移除）
//! 底：状态栏 + 保存 / 导出

extern crate gpui_kit as gpui;

mod model;
mod render;
mod store;
mod image;

use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::base::{Scrollbar, SelectableText, TextSelectionLayer};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, IconName, WindowExt as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    label::Label,
    resizable::{h_resizable, resizable_panel, v_resizable},
    status_bar::StatusBar,
    *,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_webview::WebView;
use model::Deck;
use std::path::PathBuf;

// 菜单/快捷键共用的动作（菜单项绑定 Action → 自动显示快捷键提示）
gpui::actions!(
    hppt,
    [
        NewDeck, OpenDeck, SaveDeck, SaveDeckAs, ImportMarkdown, ExportHtml, ThemeDark, ThemeLight,
        ZoomFit, Zoom100, Zoom150, Ratio169, Ratio43, Shortcuts, About, ModelConfig,
        NewSlide, DeleteSlide, PrevSlide, NextSlide, TogglePreview, Undo, Redo,
        NewOutline, GenerateDeck, StageOutline, StageSchema, StagePreview,
        AddTextElement, AddShapeElement, AddImageElement, PromptConfig
    ]
);

/// 三阶段流水线（单一状态，取代原来的 outline_mode + preview_mode 两个 bool）
///
/// `Outline` 概要 → `Schema` 工程（拖拽编辑） → `Output` 预览导出
/// 详见 `design/designs/three-stage-flow.md`
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Outline,
    Schema,
    Output,
}

impl Stage {
    /// 中文名字（阶段条 / 状态栏）
    fn label(self) -> &'static str {
        match self {
            Stage::Outline => "概要",
            Stage::Schema => "工程",
            Stage::Output => "预览导出",
        }
    }
}

/// ② 里可折叠的两个面板
#[derive(Clone, Copy, PartialEq, Eq)]
enum SidePanel {
    Console,
    Chat,
}

/// AI Chat 的一条消息
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChatRole {
    User,
    Assistant,
    /// 面板内的提示（如“已加入上下文：s1-e0”）：**不**发给模型
    Notice,
}

#[derive(Clone)]
struct ChatMsg {
    role: ChatRole,
    text: String,
}

/// 路径对话框的用途：导出 HTML / 另存为工程文件
#[derive(Clone, Copy, PartialEq, Eq)]
enum PathDialogMode {
    Export,
    SaveAs,
}

/// 「大模型配置」弹窗里的档案操作
#[derive(Debug, Clone)]
enum AiProfileAction {
    Switch(String),
    New,
    Delete,
}

/// API Key 输入框的占位文案（真 Key 永不回显，只给打码串）
fn key_placeholder(api_key: &str) -> String {
    if api_key.trim().is_empty() {
        "粘贴 API Key（保存后不回显、也无法复制出来）".to_string()
    } else {
        format!("已保存 {} · 留空保持不变，粘贴新 Key 即覆盖", store::mask_secret(api_key))
    }
}

// 旧右侧面板（文档/元素/放映 tab）的字段与方法保留在仓库里，但已不从 UI 调用了
#[allow(dead_code)]
struct App {
    /// 当前工程文件路径（启动参数 / 文件选择器决定；保存与导出都跟着它）
    deck_path: PathBuf,
    deck: Deck,
    current: usize,
    dirty: bool,
    status: SharedString,
    webview: Entity<WebView>,
    title_input: Entity<InputState>,
    body_input: Entity<InputState>,
    notes_input: Entity<InputState>,
    css_input: Entity<InputState>,
    js_input: Entity<InputState>,
    /// 选中元素的 CSS 声明（`border:1px solid #38bdf8; padding:12px`）
    style_input: Entity<InputState>,
    /// 选中元素引用的命名样式（`card muted`）
    classes_input: Entity<InputState>,
    /// 定义命名样式：名字 + CSS
    class_name_input: Entity<InputState>,
    class_css_input: Entity<InputState>,
    /// S6：元素步骤 / 点击行为
    step_input: Entity<InputState>,
    action_input: Entity<InputState>,
    /// S6：过渡「时长ms 位移px」/ 自动播放「每步秒 停顿秒」
    trans_input: Entity<InputState>,
    auto_input: Entity<InputState>,
    /// 导出对话框：目录 + 文件名
    export_dir_input: Entity<InputState>,
    export_name_input: Entity<InputState>,
    /// 原生目录选择器回来后，在 render 里回填（那边才有 Window）
    pending_export_dir: Option<String>,
    /// 最近一次导出的文件（侧栏「在 Finder 中显示」用）
    last_export: Option<PathBuf>,
    /// 选中变化后需要在 render 里回填输入框（IPC 回调里拿不到 Window）
    pending_style_sync: bool,
    /// 预览缩放：0 = 适应窗口，否则为绝对缩放（1.0 = 100%）
    preview_zoom: f32,
    /// 当前阶段（概要 / 工程 / 预览导出）：视图、WebView 显隐、主按钮全看它
    stage: Stage,
    /// 下拉菜单正展开：原生 WebView 是窗口子视图，会盖住 GPUI 的菜单浮层，
    /// 所以菜单展开期间要先把它藏起来（关闭后恢复）
    menu_open: bool,
    /// 弹窗正打开：同上，弹窗期间也要藏 WebView
    dialog_open: bool,
    /// 右侧面板当前标签：0=文档 1=元素 2=放映（旧面板；UI 已换成 AI Chat）
    right_tab: u8,
    /// 大模型配置档案（**多个**配置 + 指定其中一个生效；工程目录下的 `.hppt-ide/config.json`）
    ai_store: store::AiStore,
    /// AI Chat 消息列表
    chat_msgs: Vec<ChatMsg>,
    /// 大模型配置弹窗：接口地址 / API Key / 模型
    cfg_base_input: Entity<InputState>,
    cfg_key_input: Entity<InputState>,
    cfg_model_input: Entity<InputState>,
    /// 点了弹窗里的「清除已保存的 Key」：等下一次 render 落盘（那边有 Window 弹对话框）
    pending_clear_key: bool,
    /// 提示词配置弹窗：系统 / 概要 / 工程（三段都是多行）
    cfg_sys_prompt_input: Entity<TextareaState>,
    cfg_outline_prompt_input: Entity<TextareaState>,
    cfg_deck_prompt_input: Entity<TextareaState>,
    /// AI Chat 输入框
    chat_input: Entity<InputState>,
    /// 概要编辑器（Markdown 多行文本）
    outline_input: Entity<TextareaState>,
    /// 概要对话的 AI 消息（与工程改稿对话分开：协议不同）
    outline_msgs: Vec<ChatMsg>,
    /// AI 整篇重写概要前的快照栈（「撤销 AI 改动」用）
    outline_undo: Vec<String>,
    /// 概要对应的 `.md` 路径（从 .md 导入时确定；生成时用于落盘）
    outline_path: Option<PathBuf>,
    /// ② 阶段下面「属性 / 控制台」面板折叠起来了（只留标题条，把画布让出来）—— **默认就是折叠的**
    console_collapsed: bool,
    /// ② 阶段右侧 AI Chat 面板折叠起来了
    chat_collapsed: bool,
    /// 当前窗口宽度（每次 render 刷新）：AI Chat 面板按它的 30%~50% 取宽
    win_w: f32,
    /// 弹窗里点了「覆盖并生成 / 另存为新工程」：待办到 render 里做（那边有 Window）
    /// `Some(unique)`：unique=true 表示文件名冲突时加 -2
    pending_generate: Option<bool>,
    /// 手动加入 AI 上下文的元素 id：**只保留最新一个**（再点加入会替换掉旧的）
    chat_ctx_elements: Vec<String>,
    /// AI Chat 消息列表的滚动句柄：发消息 / 收到回复后滚到底
    chat_scroll: ScrollHandle,
    /// 正在等模型回复（面板底部显示「AI 正在思考…」）
    chat_busy: bool,
    /// 上一次回复的收尾提示（「✓ AI 已回复 · 128 字」）；发新消息时清空
    chat_reply_note: SharedString,
    /// 撤销/重做：栈里存的是整份 Deck 快照（deck 很小，整存最简单）
    undo_stack: Vec<Deck>,
    redo_stack: Vec<Deck>,
    /// 上一次提交到时间线的状态（与 `deck` 相等时无需再记）
    history_base: Deck,
    /// 底部「选中元素」面板：文本框的文字（可改）
    el_text_input: Entity<TextareaState>,
    /// 底部「选中元素」面板：X / Y / W / H（可改）
    el_x_input: Entity<InputState>,
    el_y_input: Entity<InputState>,
    el_w_input: Entity<InputState>,
    el_h_input: Entity<InputState>,
    /// 图片元素属性区：圆角 / ALT / 裁剪（inset 上右下左 %）
    el_radius_input: Entity<InputState>,
    el_alt_input: Entity<InputState>,
    el_crop_input: Entity<InputState>,
    /// 改 W 时是否自动联动 H（图片默认开；纯 UI 状态，**不进模型**）
    lock_aspect: bool,
    /// 当前外观方案：切一下即写回 `theme.mode`（编辑/预览/导出都用它）
    preview_scheme: String,
    /// 交给 webview 的整页 HTML（`hppt://` 自定义协议从这个槽位取内容）
    shell_slot: std::sync::Arc<std::sync::Mutex<String>>,
    /// 刚切换过工程文件：需要在 render 里重建全部输入框 + 窗口标题（那边才有 Window）
    pending_load_sync: bool,
    /// 预览防抖：每次改字递增，只有最新一轮才真正刷新网页
    preview_gen: u32,
    /// 页面里选中的元素 id（由 IPC 回传）
    selected: Option<String>,
    _subs: Vec<Subscription>,
}

// 旧右侧面板的 setter 目前没有 UI 入口，先保留
#[allow(dead_code)]
impl App {
    fn new(window: &mut Window, cx: &mut gpui_kit::App) -> Entity<Self> {
        window.set_window_title(&format!("my-hppt-ide v{APP_VERSION}"));
        // 启动路径：命令行第 1 个参数（文件或目录），否则 decks/deck.hppt.json
        let deck_path = store::resolve_start_path(std::env::args().nth(1));
        let (deck, status) = match store::load_from(&deck_path) {
            Ok(Some(d)) => {
                let st = open_status(&d, &deck_path);
                (d, st)
            }
            Ok(None) => (model::new_deck(), format!("新建演示（3 页）· {}", deck_path.display())),
            Err(e) => (model::new_deck(), format!("载入失败，已新建：{e}")),
        };
        let current = 0usize;

        // 预览：页面只加载这一次（后面全部走 window.__ide 增量更新，不再整页重载）
        // 页面 → Rust 走 wry 的 IPC：handler 里只把消息塞进通道，真正的处理在 GPUI task 里做
        let shell = render::preview_shell_with_scheme(&deck, current, &deck.default_scheme());
        let (tx, rx) = async_channel::unbounded::<String>();
        let drop_tx = tx.clone();
        // 重新装页面（③ 预览 → ② 工程）**不能**用 `file://`：
        // wry 0.57 在 macOS 上用「页面 URL」当 IPC Request 的 URI，而 `http::Uri` 不接受 `file://`
        // （实测 `Request::builder().uri("file:///…")` → invalid format），于是 `ipc_handler`
        // 一次都不会被调到 —— 页面能画、`window.__ide` 也在，但 select / frame 全丢，
        // 表现就是「预览回到编辑后拖不动、改不了大小」。改用自定义协议（合法 URI）后 IPC 才通。
        let shell_slot: std::sync::Arc<std::sync::Mutex<String>> =
            std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let proto_slot = shell_slot.clone();
        let builder = wry::WebViewBuilder::new()
            .with_custom_protocol("hppt".into(), move |_id, _req| {
                let body = proto_slot
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or_default()
                    .into_bytes();
                wry::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .body(std::borrow::Cow::Owned(body))
                    .expect("构造 hppt:// 响应失败")
            })
            .with_html(shell)
            // 拖文件到画布 = 插入图片（T2.1）。wry 0.57 的 `DragDropEvent::Drop` 直接给**文件路径**，
            // 所以复用同一条 IPC 通道送进 GPUI（消息体 `drop-image:<path>`），不新开通道。
            .with_drag_drop_handler(move |ev: wry::DragDropEvent| {
                if let wry::DragDropEvent::Drop { paths, .. } = ev {
                    for p in paths {
                        let _ = drop_tx.try_send(format!("drop-image:{}", p.display()));
                    }
                }
                false   // 不让 webview 自己「导航到文件」
            })
            .with_ipc_handler(move |req: wry::http::Request<String>| {
                let _ = tx.try_send(req.body().clone());
            });
        let webview = cx.new(|cx| WebView::build(builder, window, cx).expect("创建 WebView 失败"));

        let (title, body, notes) = match deck.slides.get(current) {
            Some(s) => (
                s.text_for_edit(0).to_string(),
                s.text_for_edit(1).to_string(),
                s.notes.clone(),
            ),
            None => (String::new(), String::new(), String::new()),
        };

        let title_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("幻灯片标题")
                .default_value(title)
        });
        let body_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("正文")
                .default_value(body)
        });
        let notes_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("演讲者备注")
                .default_value(notes)
        });
        let css_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("CSS（如 .el{opacity:.9}）")
        });
        let js_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("JS（在预览页里执行）")
        });

        let style_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("元素样式（CSS，选中元素后编辑）")
        });
        let classes_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("命名样式（空格分隔，如 card muted）")
        });
        let class_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("类名（如 card）")
        });
        let class_css_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("CSS（如 border:1px solid #38bdf8; padding:24px）")
        });
        let step_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("步骤序号（1..50，0=起始就在）")
        });
        let action_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("点击行为：focus | goto s3 | toggle s1-e9")
        });
        let trans_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("时长ms 位移px（如 340 14）")
                .default_value(format!(
                    "{} {}",
                    deck.transition.duration,
                    deck.transition.distance
                ))
        });
        let export_dir_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("导出目录（如 /Users/me/Desktop）")
        });
        let export_name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("文件名（如 我的演示.html）")
        });
        let auto_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("每步秒 页间停顿秒（如 2.0 1.5）")
                .default_value(format!(
                    "{} {}",
                    deck.autoplay.default_duration, deck.autoplay.slide_delay
                ))
        });

        let chat_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("给 AI 发消息…（Enter 发送，Shift+Enter 换行）")
        });

        // 概要模式：Markdown 编辑器（整块撑满，不自动变高）
        let outline_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("在此写 PPT 概要：每个 # / ## / ### 标题开一页，其下的文字当正文")
        });

        // 底部「选中元素」面板：文本元素的文字（多行，随内容长高）
        let el_text_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 6)
                .placeholder("选中文本框后在这里改文字")
        });
        // 底部「选中元素」面板：几何 X / Y / W / H
        let el_x_input = cx.new(|cx| InputState::new(window, cx).placeholder("X"));
        let el_y_input = cx.new(|cx| InputState::new(window, cx).placeholder("Y"));
        let el_w_input = cx.new(|cx| InputState::new(window, cx).placeholder("W"));
        let el_h_input = cx.new(|cx| InputState::new(window, cx).placeholder("H"));
        let el_radius_input = cx.new(|cx| InputState::new(window, cx).placeholder("圆角 px"));
        let el_alt_input = cx.new(|cx| InputState::new(window, cx).placeholder("ALT（无障碍文本）"));
        let el_crop_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("裁剪：上 右 下 左 %（如 0 10 0 10）"));

        let ai_store = store::load_store();
        let ai_config = ai_store.active().clone();
        let cfg_base_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("接口地址，如 http://coder.devops.northking.net/v1")
                .default_value(ai_config.base_url.clone())
        });
        let cfg_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("API Key（sk-…）")
                .default_value(ai_config.api_key.clone())
        });
        let cfg_model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("模型名，如 deepseek-v4.1-flash-1017")
                .default_value(ai_config.model.clone())
        });
        let cfg_sys_prompt_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder("系统提示词（全局，两个阶段都带）")
        });
        let cfg_outline_prompt_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder("概要提示词（怎么润色 Markdown 概要）")
        });
        let cfg_deck_prompt_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("工程提示词（怎么按 schema 美化布局 / 颜色 / 样式 / 交互）")
        });

        let status: SharedString = status.into();

        cx.new(|cx| {
            // 监听页面消息：ready / select / frame / log
            cx.spawn_in(window, async move |this, cx| {
                while let Ok(msg) = rx.recv().await {
                    if this
                        .update_in(cx, |app: &mut Self, window, cx| {
                            app.on_ipc(&msg, window, cx)
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();

            let mut subs = vec![
                cx.subscribe_in(
                    &title_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.set_text(0, v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &body_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.set_text(1, v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &style_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_style_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &classes_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_classes_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &step_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_step_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &action_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_action_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &trans_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_trans_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &auto_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            this.apply_auto_text(v, cx);
                        }
                    },
                ),
                cx.subscribe_in(
                    &notes_input,
                    window,
                    |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = state.read(cx).value().to_string();
                            if let Some(s) = this.deck.slides.get_mut(this.current) {
                                s.notes = v;
                            }
                            this.dirty = true;
                            // 备注不走预览刷新，自己记一步（防抖）
                            this.commit_history_soon(cx);
                            cx.notify();
                        }
                    },
                ),
            ];
            subs.shrink_to_fit();

            // AI Chat：Enter 发送（Shift+Enter 不发送）
            subs.push(cx.subscribe_in(
                &chat_input,
                window,
                |this: &mut Self, _state, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { shift, .. } = ev {
                        if !*shift {
                            this.send_chat(window, cx);
                        }
                    }
                },
            ));

            // 概要编辑器：⌘↩ → 生成演示（Textarea 把 secondary Enter 当「提交」手势抛 PressEnter）
            subs.push(cx.subscribe_in(
                &outline_input,
                window,
                |this: &mut Self, _state, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { secondary: true, .. } = ev {
                        this.generate_deck_from_outline(window, cx);
                    }
                },
            ));

            // 底部「选中元素」面板：改文本框文字 / 改几何数字
            subs.push(cx.subscribe_in(
                &el_text_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_el_text(v, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_x_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_el_frame(0, v, window, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_y_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_el_frame(1, v, window, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_w_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_el_frame(2, v, window, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_h_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_el_frame(3, v, window, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_radius_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_image_radius(v, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_alt_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_image_alt(v, cx);
                    }
                },
            ));
            subs.push(cx.subscribe_in(
                &el_crop_input,
                window,
                |this: &mut Self, state, ev: &InputEvent, _window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        let v = state.read(cx).value().to_string();
                        this.apply_image_crop(v, cx);
                    }
                },
            ));

            let preview_scheme = deck.default_scheme();
            let history_base = deck.clone();
            Self {
                deck_path,
                deck,
                current,
                dirty: false,
                status,
                webview,
                title_input,
                body_input,
                notes_input,
                css_input,
                js_input,
                style_input,
                classes_input,
                class_name_input,
                class_css_input,
                step_input,
                action_input,
                trans_input,
                auto_input,
                export_dir_input,
                export_name_input,
                pending_export_dir: None,
                last_export: None,
                pending_style_sync: false,
                preview_zoom: 0.0,
                stage: Stage::Schema,
                menu_open: false,
                dialog_open: false,
                right_tab: 0,
                ai_store,
                chat_msgs: Vec::new(),
                chat_input,
                outline_input,
                outline_msgs: Vec::new(),
                outline_undo: Vec::new(),
                outline_path: None,
                // 「属性 / 控制台」默认收起（只留标题条），把画布让出来；点标题条可展开
                console_collapsed: true,
                chat_collapsed: false,
                win_w: 1180.,
                pending_generate: None,
                chat_ctx_elements: Vec::new(),
                chat_scroll: ScrollHandle::new(),
                chat_busy: false,
                chat_reply_note: "".into(),
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
                history_base,
                el_text_input,
                el_x_input,
                el_y_input,
                el_w_input,
                el_h_input,
                el_radius_input,
                el_alt_input,
                el_crop_input,
                lock_aspect: true,
                cfg_base_input,
                cfg_key_input,
                cfg_model_input,
                pending_clear_key: false,
                cfg_sys_prompt_input,
                cfg_outline_prompt_input,
                cfg_deck_prompt_input,
                preview_scheme,
                shell_slot,
                pending_load_sync: false,
                preview_gen: 0,
                selected: None,
                _subs: subs,
            }
        })
    }

    // ───────────────────── 状态修改 ─────────────────────

    fn set_text(&mut self, nth: usize, value: String, cx: &mut Context<Self>) {
        if let Some(s) = self.deck.slides.get_mut(self.current) {
            s.set_text_for_edit(nth, value);
        }
        self.dirty = true;
        self.schedule_preview(cx);
        cx.notify();
    }

    /// 防抖刷新：连续敲字时只刷新最后一次（避免每个字符都整页 load_html）
    fn schedule_preview(&mut self, cx: &mut Context<Self>) {
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let seq = self.preview_gen;
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(60));
        cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                if this.preview_gen == seq {
                    this.push_preview(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    // ───────────────────── 页面 → Rust（IPC） ─────────────────────

    fn on_ipc(&mut self, msg: &str, _window: &mut Window, cx: &mut Context<Self>) {
        // 拖入文件（不是 JSON，而是 `drop-image:<path>`）：直接走图片导入
        if let Some(path) = msg.strip_prefix("drop-image:") {
            self.insert_images_from(vec![std::path::PathBuf::from(path)], cx);
            return;
        }
        let v: serde_json::Value = match serde_json::from_str(msg) {
            Ok(v) => v,
            Err(_) => return,
        };
        match v.get("type").and_then(|t| t.as_str()) {
            Some("ready") => {
                // 页面就绪：把当前页 + CSS + JS 发过去
                let css = self.deck.css.clone();
                let js = format!(
                    "window.__ide && window.__ide.setCss({});",
                    serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".into())
                );
                self.eval(&js, cx);
                self.push_preview(cx);
                // 不覆盖 status：载入失败等提示要留在状态栏里让用户看见
                cx.notify();
            }
            // 画布里按 Delete / Backspace（IDE_JS 只在有选中元素时发）
            Some("delete") => {
                let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if !id.is_empty() && self.selected.as_deref() == Some(id.as_str()) {
                    self.delete_selected(cx);
                } else if !id.is_empty() {
                    // 页面选中的与 Rust 记的不一致（少见）：按页面说的删
                    self.selected = Some(id);
                    self.delete_selected(cx);
                }
            }
            Some("select") => {
                self.selected = v
                    .get("id")
                    .and_then(|i| i.as_str())
                    .map(|s| s.to_string());
                self.pending_style_sync = true;
                cx.notify();
            }
            Some("frame") => {
                // 拖拽 / 缩放的落点：只改模型，再统一 apply 回 DOM
                let id = v.get("id").and_then(|i| i.as_str()).unwrap_or("");
                let num = |k: &str| v.get(k).and_then(|n| n.as_f64()).map(|n| n as f32);
                if let (Some(x), Some(y), Some(w), Some(h)) =
                    (num("x"), num("y"), num("w"), num("h"))
                {
                    let mut changed = false;
                    if let Some(el) = self.selected_element_mut() {
                        if el.id == id {
                            let f = &mut el.frame;
                            changed = f.x != x || f.y != y || f.w != w || f.h != h;
                            f.x = x;
                            f.y = y;
                            f.w = w;
                            f.h = h;
                        }
                    }
                    if changed {
                        self.dirty = true;
                        self.status = format!("{id} → {},{}  {}×{}", x, y, w, h).into();
                        // 只重建 DOM，不重跑持久化脚本：否则「脚本拖 → 回写 → apply → 再拖」会自激
                        self.push_preview_inner(false, cx);
                    }
                }
                cx.notify();
            }
            // 预览页里按 Esc（目录关着时）→ 退出预览；导出件独立打开时没有 IPC，不受影响
            Some("exit-preview") => {
                if self.in_output() {
                    self.exit_preview(cx);
                }
                cx.notify();
            }
            // 点选中框右上角小圆点：把该元素加入 AI Chat 上下文
            Some("ctx-add") => {
                if let Some(id) = v.get("id").and_then(|i| i.as_str()) {
                    let id = id.to_string();
                    // 只接受当前页里真实存在的元素
                    if let Some(slide) = self.deck.slides.get(self.current) {
                        if slide.elements.iter().any(|e| e.id == id) {
                            self.add_ctx_element(id, cx);
                            cx.notify();
                        }
                    }
                }
            }
            Some("log") => {
                if let Some(text) = v.get("text").and_then(|t| t.as_str()) {
                    self.status = text.to_string().into();
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// 把元素加入 AI 上下文（已在则只提示），并在聊天框里留一条 Notice
    /// 把元素设为 AI 上下文：**只保留最新一个**（旧的自动清掉，不再累积）
    fn add_ctx_element(&mut self, id: String, cx: &mut Context<Self>) {
        let brief = element_brief(&self.deck, &id);
        let changed = keep_only_ctx(&mut self.chat_ctx_elements, &id);
        let same = !changed;
        self.chat_msgs.push(ChatMsg {
            role: ChatRole::Notice,
            text: if same {
                format!("上下文没变：{id}（{brief}）")
            } else {
                format!("上下文已切换为：{id}（{brief}）")
            },
        });
        self.status = if same {
            format!("{id} 仍是 AI 上下文").into()
        } else {
            format!("AI 上下文：{id}（{brief}）").into()
        };
        cx.notify();
    }

    fn selected_element(&self) -> Option<&model::Element> {        let id = self.selected.as_deref()?;
        self.deck
            .slides
            .get(self.current)?
            .elements
            .iter()
            .find(|e| e.id == id)
    }

    fn selected_element_mut(&mut self) -> Option<&mut model::Element> {
        let id = self.selected.clone()?;
        self.deck
            .slides
            .get_mut(self.current)?
            .elements
            .iter_mut()
            .find(|e| e.id == id)
    }

    /// 元素样式输入框变了：解析 CSS 声明写进模型
    fn apply_style_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            self.status = "先选中一个元素再改样式".into();
            cx.notify();
            return;
        }
        let (map, rejected) = model::parse_style(&text);
        let n = map.len();
        if let Some(el) = self.selected_element_mut() {
            el.style = map;
        }
        self.dirty = true;
        self.status = if rejected.is_empty() {
            format!("元素样式已更新（{n} 条 CSS 声明）").into()
        } else {
            format!("已忽略：{}", rejected.join("、")).into()
        };
        self.schedule_preview(cx);
        cx.notify();
    }

    /// 命名样式输入框变了：解析类名列表写进模型（未定义的类会被拒）
    fn apply_classes_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            self.status = "先选中一个元素再挂样式类".into();
            cx.notify();
            return;
        }
        let names = model::parse_classes(&text);
        let (ok, unknown): (Vec<String>, Vec<String>) = names
            .into_iter()
            .partition(|n| model::class_exists(&self.deck, n));
        let n = ok.len();
        if let Some(el) = self.selected_element_mut() {
            el.classes = ok;
        }
        self.dirty = true;
        self.status = if unknown.is_empty() {
            format!("已挂 {n} 个样式类").into()
        } else {
            format!("已忽略未定义的类：{}", unknown.join("、")).into()
        };
        self.schedule_preview(cx);
        cx.notify();
    }

    /// 把类名 + CSS 存成一个命名样式（定义或覆盖）
    fn save_class(&mut self, cx: &mut Context<Self>) {
        let name = self
            .class_name_input
            .read(cx)
            .value()
            .to_string()
            .trim()
            .to_ascii_lowercase();
        let css = self.class_css_input.read(cx).value().to_string();
        if !model::valid_class_name(&name) {
            self.status = "类名不合法（小写字母/数字/连字符，≤32）".into();
            cx.notify();
            return;
        }
        let (map, rejected) = model::parse_style(&css);
        if !rejected.is_empty() {
            self.status = format!("已忽略：{}", rejected.join("、")).into();
            cx.notify();
            return;
        }
        if map.is_empty() {
            // 空 CSS = 删除这个类
            self.deck.styles.remove(&name);
            for slide in &mut self.deck.slides {
                for el in &mut slide.elements {
                    el.classes.retain(|c| c != &name);
                }
            }
            self.status = format!("已删除样式类 .{name}").into();
        } else {
            let n = map.len();
            self.deck.styles.insert(name.clone(), map);
            self.status = format!("样式类 .{name} 已保存（{n} 条声明）").into();
        }
        self.dirty = true;
        self.pending_style_sync = true;
        self.push_preview(cx);
        cx.notify();
    }

    // ───────────────────── S6：元素行为 / 页 / 放映 ─────────────────────

    /// 元素步骤序号
    fn apply_step_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            self.status = "先选中一个元素".into();
            cx.notify();
            return;
        }
        let n: u32 = text.trim().parse().unwrap_or(0);
        if let Some(el) = self.selected_element_mut() {
            el.step = n.min(50);
        }
        self.dirty = true;
        self.status = format!("步骤 = {}", n.min(50)).into();
        self.push_preview(cx);
        cx.notify();
    }

    /// 元素点击行为
    fn apply_action_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.selected.is_none() {
            self.status = "先选中一个元素".into();
            cx.notify();
            return;
        }
        match model::parse_action(&text) {
            Ok(act) => {
                if let Some(el) = self.selected_element_mut() {
                    el.action = act;
                }
                self.dirty = true;
                self.status = "点击行为已更新".into();
                self.push_preview(cx);
            }
            Err(e) => self.status = e.into(),
        }
        cx.notify();
    }

    /// 过渡「时长ms 位移px」
    fn apply_trans_text(&mut self, text: String, cx: &mut Context<Self>) {
        let parts: Vec<&str> = text.split_whitespace().collect();
        if let Some(ms) = parts.first().and_then(|v| v.parse::<u32>().ok()) {
            self.deck.transition.duration = ms.min(3000);
        }
        if let Some(px) = parts.get(1).and_then(|v| v.parse::<f32>().ok()) {
            self.deck.transition.distance = px.clamp(0.0, 240.0);
        }
        self.dirty = true;
        self.status = format!(
            "过渡 {}ms / {}px",
            self.deck.transition.duration, self.deck.transition.distance
        )
        .into();
        self.push_preview(cx);
        cx.notify();
    }

    /// 自动播放「每步秒 停顿秒」
    fn apply_auto_text(&mut self, text: String, cx: &mut Context<Self>) {
        let parts: Vec<&str> = text.split_whitespace().collect();
        if let Some(d) = parts.first().and_then(|v| v.parse::<f32>().ok()) {
            self.deck.autoplay.default_duration = d.clamp(0.2, 60.0);
        }
        if let Some(s) = parts.get(1).and_then(|v| v.parse::<f32>().ok()) {
            self.deck.autoplay.slide_delay = s.clamp(0.0, 30.0);
        }
        self.dirty = true;
        self.status = format!(
            "自动播放 {}s / 停顿 {}s",
            self.deck.autoplay.default_duration, self.deck.autoplay.slide_delay
        )
        .into();
        self.push_preview(cx);
        cx.notify();
    }

    fn set_step_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        if let Some(s) = self.deck.slides.get_mut(self.current) {
            s.step_mode = if mode == "none" { String::new() } else { mode.to_string() };
        }
        self.dirty = true;
        self.status = format!("本页步骤模式 = {mode}").into();
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_spotlight(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.deck.slides.get_mut(self.current) {
            s.spotlight = !s.spotlight;
            self.status = format!("本页 spotlight = {}", s.spotlight).into();
        }
        self.dirty = true;
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_focusable(&mut self, cx: &mut Context<Self>) {
        if let Some(el) = self.selected_element_mut() {
            el.focusable = !el.focusable;
            self.status = format!("focusable = {}", el.focusable).into();
        }
        self.dirty = true;
        self.push_preview(cx);
        cx.notify();
    }

    fn set_transition_type(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.deck.transition.kind = kind.to_string();
        self.dirty = true;
        self.status = format!("过渡类型 = {kind}").into();
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_transition_aware(&mut self, cx: &mut Context<Self>) {
        self.deck.transition.direction_aware = !self.deck.transition.direction_aware;
        self.dirty = true;
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_autoplay(&mut self, which: &str, cx: &mut Context<Self>) {
        match which {
            "enabled" => self.deck.autoplay.enabled = !self.deck.autoplay.enabled,
            "autoStart" => self.deck.autoplay.auto_start = !self.deck.autoplay.auto_start,
            _ => {}
        }
        self.dirty = true;
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_chrome(&mut self, field: &str, cx: &mut Context<Self>) {
        let c = &mut self.deck.chrome;
        match field {
            "progress" => c.progress = !c.progress,
            "dots" => c.dots = !c.dots,
            "counter" => c.counter = !c.counter,
            "nav" => c.nav = !c.nav,
            "outline" => c.outline = !c.outline,
            "hint" => c.hint = !c.hint,
            _ => {}
        }
        self.dirty = true;
        self.push_preview(cx);
        // 正在预览时直接重建预览 HTML，因为 chrome 是写进导出 HTML 的
        if self.in_output() {
            self.stage = Stage::Schema;
            self.enter_preview(cx);
            return;
        }
        cx.notify();
    }

    /// 切换外观方案：立即写回 `theme.mode`（标脏），编辑 / 预览 / 导出三处都跟着它
    fn set_scheme(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.deck.set_default_scheme(id) {
            self.status = format!("方案「{id}」不可用").into();
            cx.notify();
            return;
        }
        self.preview_scheme = id.to_string();
        self.dirty = true;
        // 方案切换 = 换 data-theme（CSS 全部现成，不重排）
        self.push_theme_to_page(cx);
        let label = self
            .deck
            .scheme_list()
            .into_iter()
            .find(|(i, _, _)| i == id)
            .map(|(_, l, _)| l)
            .unwrap_or_else(|| id.to_string());
        self.status = format!("方案：{label}").into();
        cx.notify();
    }

    /// 复制当前查看的方案为新方案（id = scheme-2 / scheme-3 …）
    fn copy_scheme(&mut self, cx: &mut Context<Self>) {
        let src = self.preview_scheme.clone();
        let Some(base) = self.deck.scheme(&src) else { return };
        let mut n = 2;
        let id = loop {
            let cand = format!("scheme-{n}");
            if !self.deck.scheme_exists(&cand) && !self.deck.theme.schemes.contains_key(&cand) {
                break cand;
            }
            n += 1;
        };
        let mut cloned = base;
        cloned.label = format!("方案 {n}");
        self.deck.theme.schemes.insert(id.clone(), cloned);
        self.deck.set_default_scheme(&id);
        self.dirty = true;
        self.preview_scheme = id.clone();
        self.push_preview(cx);
        self.status = format!("已复制为 {id}（{n}）").into();
        cx.notify();
    }

    /// 删除 deck 自定义的方案（内置 dark/light/jbf-* 不可删）
    fn delete_scheme(&mut self, cx: &mut Context<Self>) {
        let id = self.preview_scheme.clone();
        let builtin = id == "dark"
            || id == "light"
            || model::builtin_schemes().contains_key(&id);
        if builtin || !self.deck.theme.schemes.contains_key(&id) {
            self.status = format!("{id} 是内置方案，不能删除（可以改它的样式）").into();
            cx.notify();
            return;
        }
        self.deck.theme.schemes.remove(&id);
        // 删掉的刚好是默认方案 → 默认也得跟着改，否则 theme.mode 指向不存在的 id
        if self.deck.theme.mode == id {
            self.deck.theme.mode = "dark".into();
        }
        self.dirty = true;
        self.preview_scheme = self.deck.default_scheme();
        self.push_preview(cx);
        self.status = format!("已删除方案 {id}").into();
        cx.notify();
    }

    /// 标题样式预设：直接改当前方案的 `styles["h1-grad"]`
    /// preset: grad（清覆盖）/ solid（纯色）/ stroke（描边）/ chip（色块）
    fn set_title_style(&mut self, preset: &str, cx: &mut Context<Self>) {
        let id = self.preview_scheme.clone();
        let Some(sch) = self.deck.ensure_scheme_mut(&id) else { return };
        match preset {
            "grad" => {
                // 写成显式渐变（不能只删覆盖：内置方案如「科技蓝白」自带 h1-grad 覆盖）
                let mut m = std::collections::BTreeMap::new();
                for (k, v) in [
                    ("background", "linear-gradient(90deg, var(--fg), var(--accent) 45%, var(--violet))"),
                    ("background-clip", "text"),
                    ("-webkit-background-clip", "text"),
                    ("color", "transparent"),
                    ("-webkit-text-fill-color", "transparent"),
                    ("padding", "0"),
                    ("border-radius", "0"),
                    ("-webkit-text-stroke", "0"),
                ] {
                    m.insert(k.to_string(), v.to_string());
                }
                sch.styles.insert("h1-grad".to_string(), m);
            }
            other => {
                let mut m = std::collections::BTreeMap::new();
                let mut put = |k: &str, v: &str| {
                    m.insert(k.to_string(), v.to_string());
                };
                match other {
                    "solid" => {
                        put("background", "none");
                        put("background-clip", "border-box");
                        put("-webkit-background-clip", "border-box");
                        put("color", "var(--fg)");
                        put("-webkit-text-fill-color", "currentColor");
                    }
                    "stroke" => {
                        put("background", "none");
                        put("background-clip", "border-box");
                        put("-webkit-background-clip", "border-box");
                        put("color", "transparent");
                        put("-webkit-text-fill-color", "transparent");
                        put("-webkit-text-stroke", "1px var(--fg)");
                    }
                    _ => {
                        put("background", "var(--accent)");
                        put("background-clip", "border-box");
                        put("-webkit-background-clip", "border-box");
                        put("color", "var(--bg)");
                        put("-webkit-text-fill-color", "currentColor");
                        put("padding", "0 .12em");
                        put("border-radius", "8px");
                    }
                }
                sch.styles.insert("h1-grad".to_string(), m);
            }
        }
        self.dirty = true;
        self.push_preview(cx);
        self.status = format!("标题样式 → {preset}（方案 {id}）").into();
        cx.notify();
    }

    fn set_theme_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        if !self.deck.scheme_exists(mode) {
            self.status = format!("方案「{mode}」不可用").into();
            cx.notify();
            return;
        }
        self.deck.theme.mode = mode.to_string();
        // 默认方案变了：正在查看的方案同步过去，否则编辑/预览/导出会不一致
        self.preview_scheme = mode.to_string();
        self.dirty = true;
        self.status = format!("主题 mode = {mode}").into();
        self.push_preview(cx);
        cx.notify();
    }

    fn toggle_theme_remember(&mut self, cx: &mut Context<Self>) {
        self.deck.theme.remember = !self.deck.theme.remember;
        self.dirty = true;
        self.push_preview(cx);
        cx.notify();
    }

    /// 底部面板：改选中文本框的文字
    fn apply_el_text(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Text { text: t, .. } = &mut el.props {
                if *t != text {
                    *t = text;
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
        self.dirty = true;
        self.status = format!("{id} 文字已更新").into();
        self.schedule_preview(cx);
        cx.notify();
    }

    /// 底部面板：改选中元素的几何（`idx`：0=X 1=Y 2=W 3=H）
    fn apply_el_frame(&mut self, idx: usize, raw: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let t = raw.trim().to_string();
        if t.is_empty() {
            return; // 正在删除输入，不动模型
        }
        let Ok(v) = t.parse::<f32>() else {
            self.status = format!("「{t}」不是数字，{id} 未改动").into();
            cx.notify();
            return;
        };
        if !v.is_finite() {
            return;
        }
        let mut changed = false;
        // 图片 + 锁比例：改 W 自动联动 H（反之亦然），比例取自 `nat`，缺省用当前 frame
        let img_ratio: Option<f32> = if self.lock_aspect {
            self.selected_element().and_then(|e| match &e.props {
                model::Props::Image { nat, .. } => {
                    let (nw, nh) = if nat.len() == 2 && nat[0] > 0.0 && nat[1] > 0.0 {
                        (nat[0], nat[1])
                    } else {
                        (e.frame.w, e.frame.h)
                    };
                    (nw > 0.0 && nh > 0.0).then_some(nw / nh)
                }
                _ => None,
            })
        } else {
            None
        };
        if let Some(el) = self.selected_element_mut() {
            let f = &mut el.frame;
            let slot = match idx {
                0 => &mut f.x,
                1 => &mut f.y,
                2 => &mut f.w,
                3 => &mut f.h,
                _ => return,
            };
            if *slot != v {
                *slot = v;
                changed = true;
                if let Some(r) = img_ratio {
                    if idx == 2 && v > 0.0 {
                        let nh = (v / r).round().max(1.0);
                        if f.h != nh {
                            f.h = nh;
                        }
                    } else if idx == 3 && v > 0.0 {
                        let nw = (v * r).round().max(1.0);
                        if f.w != nw {
                            f.w = nw;
                        }
                    }
                }
            }
        }
        if !changed {
            return;
        }
        let (x, y, w, h) = match self.selected_element() {
            Some(e) => (e.frame.x, e.frame.y, e.frame.w, e.frame.h),
            None => return,
        };
        self.dirty = true;
        self.status = format!("{id} → {},{}  {}×{}", fmt_num(x), fmt_num(y), fmt_num(w), fmt_num(h)).into();
        // 联动改了另一边：把输入框同步回去（否则面板显示的是旧值）
        self.sync_style_input(window, cx);
        // 不重跑持久化脚本（同拖拽回写帧的理由）
        self.push_preview_inner(false, cx);
        cx.notify();
    }

    /// 图片属性区：改圆角（props.radius）
    fn apply_image_radius(&mut self, raw: String, cx: &mut Context<Self>) {
        let t = raw.trim().to_string();
        if t.is_empty() {
            return;
        }
        let Ok(v) = t.parse::<f32>() else {
            self.status = format!("「{t}」不是数字，圆角未改").into();
            cx.notify();
            return;
        };
        if !(0.0..=999.0).contains(&v) {
            self.status = "圆角超出 0–999".into();
            cx.notify();
            return;
        }
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Image { radius, .. } = &mut el.props {
                if *radius != v {
                    *radius = v;
                    changed = true;
                }
            }
        }
        if changed {
            self.dirty = true;
            self.push_preview_inner(false, cx);
            cx.notify();
        }
    }

    /// 图片属性区：改 ALT
    fn apply_image_alt(&mut self, raw: String, cx: &mut Context<Self>) {
        let v: String = raw.chars().take(200).collect();
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Image { alt, .. } = &mut el.props {
                if *alt != v {
                    *alt = v;
                    changed = true;
                }
            }
        }
        if changed {
            self.dirty = true;
            self.push_preview_inner(false, cx);
            cx.notify();
        }
    }

    /// 图片裁剪：`上 右 下 左` 四个 0–45 的百分数 → `style.clip-path: inset(...)`
    ///
    /// 空串 / 全 0 → 清掉 clip-path。裁剪只写 `style`（白名单里的 `clip-path`），**不进模型新字段**。
    fn apply_image_crop(&mut self, raw: String, cx: &mut Context<Self>) {
        let Some(value) = crop_inset_value(&raw) else {
            self.status = "裁剪要写 4 个 0–45 的数字（上 右 下 左，单位 %），例如 0 10 0 10".into();
            cx.notify();
            return;
        };
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            match value {
                Some(v) => {
                    if el.style.get("clip-path").map(|s| s.as_str()) != Some(v.as_str()) {
                        el.style.insert("clip-path".into(), v.clone());
                        changed = true;
                        self.status = format!("已裁剪：{v}").into();
                    }
                }
                None => {
                    if el.style.remove("clip-path").is_some() {
                        changed = true;
                        self.status = "已清除裁剪".into();
                    }
                }
            }
        }
        if changed {
            self.dirty = true;
            self.push_preview_inner(false, cx);
            cx.notify();
        }
    }

    /// 图片：切换 fit（contain / cover / fill）
    fn set_image_fit(&mut self, fit: &str, cx: &mut Context<Self>) {
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Image { fit: f, .. } = &mut el.props {
                if f != fit {
                    *f = fit.to_string();
                    changed = true;
                }
            }
        }
        if changed {
            self.dirty = true;
            self.push_preview_inner(false, cx);
            cx.notify();
        }
    }

    /// 图片：还原原始比例（用 nat 把 H 拉回等比，保持 x/y/w）
    fn reset_image_aspect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Image { nat, .. } = &el.props {
                let (nw, nh) = if nat.len() == 2 && nat[0] > 0.0 && nat[1] > 0.0 {
                    (nat[0], nat[1])
                } else {
                    (el.frame.w, el.frame.h)
                };
                if nw > 0.0 && nh > 0.0 {
                    let h = (el.frame.w * nh / nw).round().max(1.0);
                    if el.frame.h != h {
                        el.frame.h = h;
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.dirty = true;
            self.status = format!("{id}：已还原原始比例").into();
            self.sync_style_input(window, cx);
            self.push_preview_inner(false, cx);
            cx.notify();
        } else {
            self.status = format!("{id}：比例已经是原始的").into();
            cx.notify();
        }
    }

    // ───────────────────── 撤销 / 重做 ─────────────────────

    /// 历史栈上限（步）
    const MAX_UNDO: usize = 20;

    /// 把「上一次提交后发生的变化」记成一步（deck 与 `history_base` 相等时什么也不做）
    fn commit_history(&mut self) {
        if self.deck == self.history_base {
            return;
        }
        self.undo_stack.push(self.history_base.clone());
        if self.undo_stack.len() > Self::MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.history_base = self.deck.clone();
    }

    /// 防抖版：停手 300ms 后把这段变化记成一步（连续敲字只算一步）。
    /// 多个定时器同时挂着也没关系：`commit_history` 自己会按 `history_base` 去重。
    fn commit_history_soon(&mut self, cx: &mut Context<Self>) {
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(300));
        cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, _| this.commit_history()).ok();
        })
        .detach();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        // 把还没入栈的修改先收进来，否则会丢一步
        self.commit_history();
        let Some(prev) = self.undo_stack.pop() else {
            self.status = "没有可撤销的步骤".into();
            cx.notify();
            return;
        };
        self.redo_stack.push(self.history_base.clone());
        self.history_base = prev.clone();
        self.deck = prev;
        self.after_history_jump("已撤销", cx);
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.redo_stack.pop() else {
            self.status = "没有可重做的步骤".into();
            cx.notify();
            return;
        };
        self.undo_stack.push(self.history_base.clone());
        self.history_base = next.clone();
        self.deck = next;
        self.after_history_jump("已重做", cx);
    }

    /// 撤销/重做跳跃后：校对选中项、重建全部输入框并刷新预览
    fn after_history_jump(&mut self, what: &str, cx: &mut Context<Self>) {
        // 选中元素可能已不存在
        if let Some(id) = self.selected.clone() {
            let still_there = self
                .deck
                .slides
                .get(self.current)
                .map(|s| s.elements.iter().any(|e| e.id == id))
                .unwrap_or(false);
            if !still_there {
                self.selected = None;
            }
        }
        if self.current >= self.deck.slides.len() {
            self.current = self.deck.slides.len().saturating_sub(1);
        }
        // 外观方案跟着 deck 走：撤销/重做一次方案切换时，正在查看的方案也得回去
        // （`set_scheme` / `set_theme_mode` 都是同时改 theme.mode 和 preview_scheme）
        self.preview_scheme = self.deck.default_scheme();
        self.dirty = true;
        self.pending_load_sync = true; // render 里会 sync_all_inputs + push_preview
        self.pending_style_sync = true;
        self.status = format!(
            "{what}（撤销 {} 步 / 重做 {} 步）",
            self.undo_stack.len(),
            self.redo_stack.len()
        )
        .into();
        cx.notify();
    }

    /// 把选中元素的 style / classes 回填到输入框（需要 Window，只能在 render / 事件回调里做）
    fn sync_style_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 底部「选中元素」面板：文字 / X Y W H
        let (text, frame) = match self.selected_element() {
            Some(e) => (
                match &e.props {
                    model::Props::Text { text, .. } => text.clone(),
                    _ => String::new(),
                },
                Some(e.frame.clone()),
            ),
            None => (String::new(), None),
        };
        self.el_text_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
        let num = |f: Option<&model::Frame>, k: usize| -> String {
            match (f, k) {
                (Some(f), 0) => fmt_num(f.x),
                (Some(f), 1) => fmt_num(f.y),
                (Some(f), 2) => fmt_num(f.w),
                (Some(f), 3) => fmt_num(f.h),
                _ => String::new(),
            }
        };
        let (nx, ny, nw, nh) = (
            num(frame.as_ref(), 0),
            num(frame.as_ref(), 1),
            num(frame.as_ref(), 2),
            num(frame.as_ref(), 3),
        );
        self.el_x_input.update(cx, |s, cx| s.set_value(nx, window, cx));
        self.el_y_input.update(cx, |s, cx| s.set_value(ny, window, cx));
        self.el_w_input.update(cx, |s, cx| s.set_value(nw, window, cx));
        self.el_h_input.update(cx, |s, cx| s.set_value(nh, window, cx));

        // 图片属性区：圆角 / ALT
        let (radius_txt, alt_txt) = match self.selected_element() {
            Some(e) => match &e.props {
                model::Props::Image { radius, alt, .. } => {
                    (if *radius > 0.0 { fmt_num(*radius) } else { String::new() }, alt.clone())
                }
                _ => (String::new(), String::new()),
            },
            None => (String::new(), String::new()),
        };
        self.el_radius_input
            .update(cx, |s, cx| s.set_value(radius_txt, window, cx));
        self.el_alt_input
            .update(cx, |s, cx| s.set_value(alt_txt, window, cx));
        let crop_txt = self
            .selected_element()
            .and_then(|e| e.style.get("clip-path").cloned())
            .map(|c| crop_text_of_inset(&c))
            .unwrap_or_default();
        self.el_crop_input
            .update(cx, |s, cx| s.set_value(crop_txt, window, cx));

        let text = self
            .selected_element()
            .map(|e| model::style_to_text(&e.style))
            .unwrap_or_default();
        self.style_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
        let names = self
            .selected_element()
            .map(|e| model::classes_to_text(&e.classes))
            .unwrap_or_default();
        self.classes_input
            .update(cx, |s, cx| s.set_value(names, window, cx));

        let (step, action) = match self.selected_element() {
            Some(e) => (e.step.to_string(), model::action_to_text(&e.action)),
            None => (String::new(), String::new()),
        };
        self.step_input.update(cx, |s, cx| s.set_value(step, window, cx));
        self.action_input
            .update(cx, |s, cx| s.set_value(action, window, cx));
    }

    /// 删除选中元素
    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        if let Some(slide) = self.deck.slides.get_mut(self.current) {
            slide.elements.retain(|e| e.id != id);
        }
        self.selected = None;
        self.pending_style_sync = true;
        self.dirty = true;
        self.status = format!("已删除元素 {id}").into();
        self.push_preview(cx);
        cx.notify();
    }

    /// 层级上下移（delta: +1 上移一层 / -1 下移一层）
    fn move_selected(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        if let Some(slide) = self.deck.slides.get_mut(self.current) {
            if let Some(i) = slide.elements.iter().position(|e| e.id == id) {
                let j = i as i32 + delta;
                if j >= 0 && (j as usize) < slide.elements.len() {
                    slide.elements.swap(i, j as usize);
                    self.dirty = true;
                    self.status = format!("{id} 层级 → {}", j + 1).into();
                    self.push_preview(cx);
                }
            }
        }
        cx.notify();
    }

    /// 重新渲染预览：把当前页 HTML 交给页内编辑层（不再整页 load_html）
    fn push_preview(&mut self, cx: &mut Context<Self>) {
        self.push_preview_inner(true, cx);
    }

    /// `run_js=false`：只重建 DOM，不重跑工程脚本（避免拖拽回写时自激）
    fn push_preview_inner(&mut self, run_js: bool, cx: &mut Context<Self>) {
        if self.in_output() {
            return; // 预览模式下 WebView 装的是导出 HTML，没有 window.__ide
        }
        let html = match self.deck.slides.get(self.current) {
            Some(s) => render::slide_html(&self.deck, s),
            None => String::new(),
        };
        let js = format!(
            "window.__ide && window.__ide.apply({}, {}, {}, {});",
            serde_json::to_string(&html).unwrap_or_else(|_| "\"\"".into()),
            serde_json::to_string(&self.deck.js).unwrap_or_else(|_| "\"\"".into()),
            if run_js { "true" } else { "false" },
            serde_json::to_string(&self.deck.css).unwrap_or_else(|_| "\"\"".into()),
        );
        self.eval(&js, cx);
        // 主题（方案颜色/字体/样式覆盖）也可能变了 → 跟页面同步一份
        self.push_theme_to_page(cx);
    }

    /// 用户当前选定的外观方案 id：正在看的那套（`preview_scheme`），失效就退回 `theme.mode`
    fn active_scheme_id(&self) -> String {
        if self.deck.scheme_exists(&self.preview_scheme) {
            self.preview_scheme.clone()
        } else {
            self.deck.default_scheme()
        }
    }

    /// 把模型里的主题拨到运行中的页面：替换 `#theme-css` + 设 `<html data-theme>`。
    ///
    /// 编辑视图（预览壳）跟预览/导出用同一份 CSS 和同一个方案 id，三处才能一致。
    fn push_theme_to_page(&mut self, cx: &mut Context<Self>) {
        let scheme = self.active_scheme_id();
        let sid =
            serde_json::to_string(&scheme).unwrap_or_else(|_| "\"dark\"".into());
        let css = serde_json::to_string(&render::theme_css_for_preview(&self.deck))
            .unwrap_or_else(|_| "\"\"".into());
        let js = format!(
            "window.__ide && window.__ide.setThemeCss({css});\n\
             window.__ide && window.__ide.setScheme({sid});"
        );
        self.eval(&js, cx);
    }

    /// 向页内编辑层发一条命令
    fn eval(&mut self, js: &str, cx: &mut Context<Self>) {
        self.webview.update(cx, |view, _| {
            if let Err(e) = view.raw().evaluate_script(js) {
                eprintln!("evaluate_script 失败：{e}");
            }
        });
    }

    /// 在页面里新增一个元素（进模型 → 再同步 DOM）
    fn add_element(&mut self, kind: &str, cx: &mut Context<Self>) {
        let id = match self.deck.slides.get_mut(self.current) {
            Some(s) => {
                if kind == "text" {
                    s.add_text()
                } else {
                    s.add_shape()
                }
            }
            None => return,
        };
        self.dirty = true;
        self.status = format!("已新增 {kind} 元素 {id}").into();
        self.push_preview(cx);
        cx.notify();
    }

    /// 插入图片（⌘⇧I / ＋元素 → 图片…）：原生选择器（**可多选**）→ 字节进 `deck.assets`
    /// → 每个文件一个图片元素（居中、等比，第 i 张错开 16px）。
    ///
    /// 失败的逐条写进状态栏，**成功的照常插入**（不整体回滚）。一次 `commit_history` = 撤销全撤。
    fn add_image_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("插入图片（png / jpg / gif / svg / webp / avif / bmp）".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = rx.await;
            this.update_in(cx, |app, _window, cx| {
                if let Ok(Ok(Some(paths))) = picked {
                    app.insert_images_from(paths, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// 把选中的文件逐个导入为图片元素（失败逐条报原因，成功的照常插）
    fn insert_images_from(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let slide_idx = self.current;
        if self.deck.slides.get(slide_idx).is_none() {
            self.status = "当前没有幻灯片，先新建一页".into();
            cx.notify();
            return;
        }
        let mut ok = 0usize;
        let mut errs: Vec<String> = Vec::new();
        let mut total_bytes = 0u64;
        let mut offset = 0i32;
        let mut no_nat = 0usize;
        for p in &paths {
            match image::import_image(&mut self.deck, p) {
                Ok(img) => {
                    let id = image::add_image_to_slide(&mut self.deck, slide_idx, &img);
                    match id {
                        Some(id) => {
                            ok += 1;
                            total_bytes += img.bytes;
                            if img.w <= 0.0 || img.h <= 0.0 {
                                no_nat += 1;
                            }
                            // 多张错开摆（跟 add_text 同一个套路）
                            if offset > 0 {
                                if let Some(el) = self
                                    .deck
                                    .slides
                                    .get_mut(slide_idx)
                                    .and_then(|s| s.elements.iter_mut().find(|e| e.id == id))
                                {
                                    el.frame.x = (el.frame.x + offset as f32).max(0.0);
                                    el.frame.y = (el.frame.y + offset as f32).max(0.0);
                                }
                            }
                            offset += 16;
                        }
                        None => errs.push(format!("{} 没插进去", p.display())),
                    }
                }
                Err(e) => errs.push(e),
            }
        }
        if ok == 0 {
            self.status = format!("图片未插入：{}", errs.join("；")).into();
            cx.notify();
            return;
        }
        self.dirty = true;
        let mb = total_bytes as f64 / 1024.0 / 1024.0;
        let mut msg = format!(
            "已插入 {ok} 张图片（共 {mb:.2} MB，工程内联共 {} 张）",
            self.deck.assets.len()
        );
        if no_nat > 0 {
            msg.push_str(&format!(" · {no_nat} 张读不到原始尺寸，已按 16:9 放置"));
        }
        if !errs.is_empty() {
            msg.push_str(&format!(" · 跳过 {} 个：{}", errs.len(), errs.join("；")));
        }
        self.status = msg.into();
        self.push_preview(cx);
        cx.notify();
    }

    /// 图片属性区（下方面板，选中 image 元素时追加）
    fn render_image_block(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (src_txt, nat_txt, bytes_txt, fit_now) = match self.selected_element() {
            Some(e) => match &e.props {
                model::Props::Image { src, fit, nat, .. } => {
                    let bytes = src
                        .trim()
                        .strip_prefix("asset:")
                        .and_then(|k| self.deck.assets.get(k))
                        .map(|u| u.len() * 3 / 4)
                        .unwrap_or(0);
                    let nat_txt = if nat.len() == 2 {
                        format!("{}×{}", fmt_num(nat[0]), fmt_num(nat[1]))
                    } else {
                        "尺寸未知".to_string()
                    };
                    (
                        image::short_src(src),
                        nat_txt,
                        format!("{:.2} MB", bytes as f64 / 1024.0 / 1024.0),
                        fit.clone(),
                    )
                }
                _ => (String::new(), String::new(), String::new(), String::new()),
            },
            None => (String::new(), String::new(), String::new(), String::new()),
        };
        let fit_btn = |id: &'static str, key: &'static str, label: &'static str, cx: &mut Context<Self>| {
            let active = fit_now == key;
            Button::new(id)
                .when(active, |b| b.primary())
                .when(!active, |b| b.outline())
                .small()
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.set_image_fit(key, cx)))
        };
        v_flex()
            .w_full()
            .gap_1()
            .pt_1()
            .child(
                Label::new(format!("图片 · {src_txt} · {nat_txt} · {bytes_txt}")).text_xs(),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(fit_btn("img-fit-contain", "contain", "适应", cx))
                    .child(fit_btn("img-fit-cover", "cover", "填充", cx))
                    .child(fit_btn("img-fit-fill", "fill", "拉伸", cx)),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(Label::new("圆角").text_xs())
                            .child(div().w(px(72.)).child(Input::new(&self.el_radius_input))),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(Label::new("ALT").text_xs())
                            .child(div().w(px(180.)).child(Input::new(&self.el_alt_input))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(Label::new("裁剪").text_xs())
                    .child(div().w(px(220.)).child(Input::new(&self.el_crop_input)))
                    .child(
                        Button::new("img-crop-clear")
                            .outline()
                            .small()
                            .label("清除")
                            .on_click(cx.listener(|this, _, _, cx| this.apply_image_crop("0 0 0 0".into(), cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        Button::new("img-lock")
                            .when(self.lock_aspect, |b| b.primary())
                            .when(!self.lock_aspect, |b| b.outline())
                            .small()
                            .label(if self.lock_aspect { "锁定比例：开" } else { "锁定比例：关" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.lock_aspect = !this.lock_aspect;
                                this.status = if this.lock_aspect {
                                    "已开启锁定比例（改 W 自动联动 H）".into()
                                } else {
                                    "已关闭锁定比例（W / H 各自独立）".into()
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("img-replace")
                            .outline()
                            .small()
                            .label("替换…")
                            .on_click(cx.listener(|this, _, window, cx| this.replace_image(window, cx))),
                    )
                    .child(
                        Button::new("img-reset-aspect")
                            .outline()
                            .small()
                            .label("还原比例")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_image_aspect(window, cx)
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        Button::new("img-fit-canvas")
                            .outline()
                            .small()
                            .label("适应画布")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.image_fit_canvas(false, window, cx)
                            })),
                    )
                    .child(
                        Button::new("img-cover-canvas")
                            .outline()
                            .small()
                            .label("填充画布")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.image_fit_canvas(true, window, cx)
                            })),
                    ),
            )
    }

    /// 图片：替换文件（保留 frame / fit / radius / alt）
    fn replace_image(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("替换图片".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = rx.await;
            this.update_in(cx, |app, _window, cx| {
                let Ok(Ok(Some(paths))) = picked else { return };
                let Some(p) = paths.into_iter().next() else { return };
                let Some(id) = app.selected.clone() else { return };
                match image::import_image(&mut app.deck, &p) {
                    Ok(img) => {
                        let nat = if img.w > 0.0 && img.h > 0.0 {
                            vec![img.w, img.h]
                        } else {
                            Vec::new()
                        };
                        let mut changed = false;
                        if let Some(el) = app.selected_element_mut() {
                            if let model::Props::Image { src, nat: n, .. } = &mut el.props {
                                *src = img.src.clone();
                                *n = nat;
                                changed = true;
                            }
                        }
                        if changed {
                            app.dirty = true;
                            app.status = format!("{id}：图片已替换（{}）", image::short_src(&img.src)).into();
                            app.push_preview(cx);
                        }
                        cx.notify();
                    }
                    Err(e) => {
                        app.status = format!("替换失败：{e}").into();
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// 图片：适应画布（contain，90% 居中）/ 填充画布（cover，铺满整页）
    fn image_fit_canvas(&mut self, cover: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else { return };
        let (cw, ch) = (self.deck.meta.w, self.deck.meta.h);
        let mut changed = false;
        if let Some(el) = self.selected_element_mut() {
            if let model::Props::Image { fit, nat, .. } = &mut el.props {
                if cover {
                    *fit = "cover".into();
                    el.frame = model::Frame { x: 0.0, y: 0.0, w: cw, h: ch, rot: el.frame.rot };
                } else {
                    *fit = "contain".into();
                    let (nw, nh) = if nat.len() == 2 && nat[0] > 0.0 && nat[1] > 0.0 {
                        (nat[0], nat[1])
                    } else {
                        (el.frame.w.max(1.0), el.frame.h.max(1.0))
                    };
                    let k = ((cw * 0.9) / nw).min((ch * 0.9) / nh);
                    let w = (nw * k).round().max(1.0);
                    let h = (nh * k).round().max(1.0);
                    el.frame = model::Frame {
                        x: ((cw - w) / 2.0).round(),
                        y: ((ch - h) / 2.0).round(),
                        w,
                        h,
                        rot: el.frame.rot,
                    };
                }
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
            self.status = format!(
                "{id}：已{}",
                if cover { "填充画布（cover）" } else { "适应画布（contain）" }
            )
            .into();
            self.sync_style_input(window, cx);
            self.push_preview(cx);
            cx.notify();
        }
    }

    /// 把样式框里的 CSS 应用给预览页，并写进工程（跟着导出走）
    fn apply_css(&mut self, cx: &mut Context<Self>) {
        let css = self.css_input.read(cx).value().to_string();
        self.deck.css = css.clone();
        self.dirty = true;
        let js = format!(
            "window.__ide && window.__ide.setCss({});",
            serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".into())
        );
        self.eval(&js, cx);
        self.status = format!("已应用 CSS（{} 字符，随工程保存/导出）", css.chars().count()).into();
        cx.notify();
    }

    /// 运行脚本框里的 JS
    fn run_script(&mut self, cx: &mut Context<Self>) {
        let code = self.js_input.read(cx).value().to_string();
        if code.trim().is_empty() {
            // 空 = 清空工程脚本
            self.deck.js.clear();
            self.dirty = true;
            self.push_preview(cx);
            self.status = "已清空工程脚本（deck.js）".into();
            cx.notify();
            return;
        }
        // 持久化：脚本进 deck.js，随工程保存/导出；再整页重放一次（apply 会重新运行它）
        self.deck.js = code;
        self.dirty = true;
        self.push_preview(cx);
        self.status = "脚本已存进工程（deck.js）并运行".into();
        cx.notify();
    }

    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (t, b, n) = match self.deck.slides.get(self.current) {
            Some(s) => (
                s.text_for_edit(0).to_string(),
                s.text_for_edit(1).to_string(),
                s.notes.clone(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        self.title_input
            .update(cx, |s, cx| s.set_value(t, window, cx));
        self.body_input
            .update(cx, |s, cx| s.set_value(b, window, cx));
        self.notes_input
            .update(cx, |s, cx| s.set_value(n, window, cx));
    }

    fn select_slide(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i >= self.deck.slides.len() {
            return;
        }
        self.current = i;
        self.selected = None;
        self.pending_style_sync = true;
        self.sync_inputs(window, cx);
        self.push_preview(cx);
        cx.notify();
    }

    fn add_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.deck.next_slide_id();
        let slide = model::make_slide("content", &id, "新的一页", "");
        let at = (self.current + 1).min(self.deck.slides.len());
        self.deck.slides.insert(at, slide);
        self.dirty = true;
        self.status = format!("已新建第 {} 页", at + 1).into();
        self.select_slide(at, window, cx);
    }

    fn delete_slide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.deck.slides.len() <= 1 {
            self.status = "至少保留一页".into();
            cx.notify();
            return;
        }
        self.deck.slides.remove(self.current);
        self.current = self.current.min(self.deck.slides.len() - 1);
        self.dirty = true;
        self.status = "已删除一页".into();
        self.sync_inputs(window, cx);
        self.push_preview(cx);
        cx.notify();
    }

    fn set_layout(&mut self, layout: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.deck.slides.get_mut(self.current) {
            s.relayout(layout);
        }
        self.dirty = true;
        self.status = format!("版式改为 {layout}").into();
        self.sync_inputs(window, cx);
        self.push_preview(cx);
        cx.notify();
    }

    /// 文件选择器：打开一个 `*.hppt.json`
    fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("打开 .hppt.json".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = rx.await;
            this.update_in(cx, |app, window, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(p) = paths.into_iter().next() {
                        if model::is_deck_file(&p) {
                            app.load_path(p, window, cx);
                        } else {
                            let name = p
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            app.status = format!("只能打开 .hppt.json 工程文件（选到了 {name}）").into();
                            cx.notify();
                        }
                    }
                }
                Ok(Ok(None)) => {
                    app.status = "已取消".into();
                    cx.notify();
                }
                Ok(Err(e)) => {
                    app.status = format!("选择文件失败：{e}").into();
                    cx.notify();
                }
                Err(_) => {}
            })
            .ok();
        })
        .detach();
    }

    /// 载入指定路径的工程文件（最近路径、状态、窗口标题全部跟着走）
    fn load_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match store::load_from(&path) {
            Ok(Some(deck)) => {
                self.deck = deck;
                self.deck_path = path;
                self.current = 0;
                self.selected = None;
                self.preview_scheme = self.deck.default_scheme();
                self.dirty = false;
                self.status = open_status(&self.deck, &self.deck_path).into();
                self.sync_all_inputs(window, cx);
                self.push_preview(cx);
                self.set_window_title(window);
                cx.notify();
            }
            Ok(None) => {
                self.status = format!("文件不存在：{}", path.display()).into();
                cx.notify();
            }
            Err(e) => {
                self.status = format!("打开失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 换画布比例（16:9 ⇄ 4:3）：内容等比缩到全部装得下并居中（等同 PowerPoint「保证适合」）
    fn set_canvas_ratio(&mut self, w: f32, h: f32, cx: &mut Context<Self>) {
        if (self.deck.meta.w - w).abs() < 0.5 && (self.deck.meta.h - h).abs() < 0.5 {
            self.status = format!("已经是 {} 画布", self.deck.ratio_label()).into();
            cx.notify();
            return;
        }
        self.deck.set_canvas(w, h);
        self.dirty = true;
        let js = format!("window.__ide && window.__ide.setCanvas({w}, {h});");
        self.eval(&js, cx);
        self.push_preview(cx);
        self.status = format!(
            "画布 {}×{}（{}）· 内容等比缩小到装得下",
            w as u32,
            h as u32,
            self.deck.ratio_label()
        )
        .into();
        cx.notify();
    }

    /// 预览缩放：0 = 适应窗口；1.0 = 100%；1.5 = 150%
    fn set_preview_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        self.preview_zoom = zoom;
        let js = format!("window.__ide && window.__ide.setZoom({zoom:.3});");
        self.eval(&js, cx);
        self.status = if zoom <= 0.0 {
            "预览缩放：适应窗口".into()
        } else {
            format!("预览缩放：{:.0}%", zoom * 100.0).into()
        };
        cx.notify();
    }

    /// 当前在概要阶段？
    fn is_outline(&self) -> bool {
        self.stage == Stage::Outline
    }

    /// 当前在预览导出阶段？
    fn in_output(&self) -> bool {
        self.stage == Stage::Output
    }

    /// **WebView 显隐的唯一入口**：原生子视图会在非工程阶段或浮层期间盖住 GPUI 内容。
    ///
    /// `want = 在工程/输出阶段 ∧ 没有菜单/弹窗盖在上面`。
    /// 任何想改显隐的调用点只改 flag，然后调这个函数，不自己算。
    fn sync_webview(&mut self, cx: &mut Context<Self>) {
        let want = self.stage != Stage::Outline && !self.menu_open && !self.dialog_open;
        self.webview.update(cx, |view, _| {
            if want {
                view.show();
            } else {
                view.hide();
            }
        });
    }

    /// 下拉菜单展开/收起：展开期间隐藏 WebView（否则菜单右侧会被 WebView 盖掉）
    fn set_menu_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.menu_open = open;
        self.sync_webview(cx);
    }

    /// 弹窗打开/关闭：打开期间隐藏 WebView
    fn set_dialog_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialog_open = open;
        self.sync_webview(cx);
    }

    /// 把一份完整 HTML 装进 WebView：写进 `shell_slot`，再由 `hppt://` 自定义协议供页面读取。
    ///
    /// **不能用 `file://` + 临时文件**（wry 0.57 的 macOS IPC 会因此静默失效，见 [`doc_url_for`]）。
    fn load_html_into_webview(&mut self, html: &str, anchor: &str, cx: &mut Context<Self>) {
        self.preview_gen = self.preview_gen.wrapping_add(1);
        // 内容放进共享槽位，由 `hppt://` 协议处理器取（不再写临时文件：file:// 会让 IPC 静默失效）
        match self.shell_slot.lock() {
            Ok(mut g) => *g = html.to_string(),
            Err(e) => {
                self.status = format!("装载页面失败：{e}").into();
                cx.notify();
                return;
            }
        }
        // 路径里的自增编号：同一个 URL 只差 `#anchor` 时 WebKit 视为「同文档片段导航」，
        // 不会重新读内容（以前第二次进预览会继续显示编辑壳），换路径才能强制整页重载。
        let url = doc_url_for(self.preview_gen, anchor);
        self.webview.update(cx, |view, _| view.load_url(&url));
    }

    /// 进入「预览」：装导出 HTML 本体（含 chrome / 翻页 / 目录 / 主题），从当前页开始
    fn enter_preview(&mut self, cx: &mut Context<Self>) {
        if self.in_output() {
            return;
        }
        // 先把待写的改动落盘意识保留（不自动保存），只切视图
        // 预览要跟「正在查看的方案」一致：不能直接用 deck.theme.mode（那是默认方案）
        let mode = self.preview_scheme.clone();
        // remember 恒为 false：预览里的方案必须就是「正在查看」那个。
        // 否则 html 里的 bootstrap 会被 localStorage['hppt-theme']（以前在预览/导出件里
        // 按 T 键留下的旧选择）顶掉，导致预览不跟着切换。
        // 独立导出的 HTML 仍按 deck.theme.remember 记住用户的切换。
        let html = render::export_document_with_scheme(&self.deck, &mode, false);
        let anchor = format!("#{}", self.current + 1);
        self.load_html_into_webview(&html, &anchor, cx);
        self.stage = Stage::Output;
        self.sync_webview(cx); // 菜单/弹窗还开着时会被摁住，关掉后再恢复
        self.status = format!(
            "预览中（与导出 HTML 一致）· 共 {} 页 · 点「← 返回编辑」/ Esc / ⌘⇧P 返回",
            self.deck.slides.len()
        )
        .into();
        cx.notify();
    }

    /// 退出「预览」：把编辑预览壳装回去（`ready` IPC 回来后会重新推当前页）
    fn exit_preview(&mut self, cx: &mut Context<Self>) {
        if !self.in_output() {
            return;
        }
        let shell = render::preview_shell_with_scheme(&self.deck, self.current, &self.preview_scheme);
        self.load_html_into_webview(&shell, "", cx);
        self.stage = Stage::Schema;
        self.sync_webview(cx);
        self.status = "已退出预览".into();
        cx.notify();
    }

    fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        if self.in_output() {
            self.exit_preview(cx);
        } else {
            self.enter_preview(cx);
        }
    }

    /// ③ 预览导出阶段的 body：WebView 里就是导出 HTML 本体
    ///
    /// 顶条：`← 返回编辑` ｜ 目标文件 ｜ 放映界面 ⚙ ｜ 导出 HTML…
    fn render_output_body(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, _, html_default) = self.deck_siblings();
        let target = self.last_export.clone().unwrap_or(html_default);
        v_flex()
            .id("stage-output")
            .size_full()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .bg(cx.theme().sidebar)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("exit-preview")
                            .small()
                            .label("← 返回编辑")
                            .on_click(cx.listener(|this, _, _, cx| this.exit_preview(cx))),
                    )
                    .child(
                        Label::new(format!("目标：{}", target.display()))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(div().flex_1())
                    .child(self.render_chrome_button(cx)),
            )
            .child(self.render_preview_slot(cx))
    }

    /// 预览区插槽：弹窗/菜单打开期间 WebView 必须隐藏（它是原生子视图，会盖住浮层），
    /// 但那样只剩一片空白 → 铺一层占位（当前页标题 + 提示），看起来是暂时隐藏而不是白屏。
    fn render_preview_slot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden = self.dialog_open || self.menu_open;
        let title = self
            .deck
            .slides
            .get(self.current)
            .map(|s| s.short_title_max(24))
            .unwrap_or_default();
        div()
            .relative()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(self.webview.clone())
            .when(hidden, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_end()
                        .gap_1()
                        .p_3()
                        .bg(cx.theme().secondary)
                        .child(
                            Label::new(format!("第 {} 页 · {title}", self.current + 1))
                                .text_sm()
                                .text_color(cx.theme().foreground),
                        )
                        .child(
                            Label::new("预览暂时隐藏，关闭对话框/菜单后自动恢复")
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
            })
    }

    /// 窗口标题显示当前文件名
    fn set_window_title(&self, window: &mut Window) {
        let name = self
            .deck_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("未命名");
        window.set_window_title(&format!("my-hppt-ide — {name}"));
    }

    /// 把整份 deck 的内容同步到所有输入框（换文件后调用）
    fn sync_all_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_inputs(window, cx);
        self.sync_style_input(window, cx);
        let trans = format!(
            "{} {}",
            self.deck.transition.duration, self.deck.transition.distance
        );
        let auto = format!(
            "{} {}",
            self.deck.autoplay.default_duration, self.deck.autoplay.slide_delay
        );
        let css = self.deck.css.clone();
        let js = self.deck.js.clone();
        self.trans_input.update(cx, |s, cx| s.set_value(trans, window, cx));
        self.auto_input.update(cx, |s, cx| s.set_value(auto, window, cx));
        self.css_input.update(cx, |s, cx| s.set_value(css, window, cx));
        self.js_input.update(cx, |s, cx| s.set_value(js, window, cx));
    }

    /// ⌘S：**按当前阶段保存对应产物**
    ///
    /// ① 概要 → 写 `<同名>.md`；② 工程 → 写 `.hppt.json`；③ 输出 → 导出 `.html`。
    fn save(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Outline => self.save_outline_md(cx),
            Stage::Schema => self.save_deck(cx),
            Stage::Output => self.save_export_default(cx),
        }
    }

    /// ① 保存概要：`<同名>.md`
    fn save_outline_md(&mut self, cx: &mut Context<Self>) {
        let md = self.outline_text(cx);
        if md.trim().is_empty() {
            self.status = "概要为空，没什么可保存的".into();
            cx.notify();
            return;
        }
        let (md_path, _, _) = self.deck_siblings();
        match store::save_text_to(&md, &md_path) {
            Ok(p) => {
                self.outline_path = Some(md_path.clone());
                self.status = format!("已保存概要 → {}", p.display()).into();
            }
            Err(e) => self.status = format!("概要保存失败：{e}").into(),
        }
        cx.notify();
    }

    /// ② 保存工程：`<同名>.hppt.json`
    fn save_deck(&mut self, cx: &mut Context<Self>) {
        let errs = model::validate(&self.deck);
        if !errs.is_empty() {
            self.status = format!("保存失败：{}", errs.join("；")).into();
            cx.notify();
            return;
        }
        // 剪掉未被引用的图片资产（改图 / 删元素后不留死重量）；模型变了就算 dirty
        let pruned = image::prune_assets(&mut self.deck);
        if pruned > 0 {
            self.dirty = true;
        }
        match store::save_deck_to(&self.deck, &self.deck_path) {
            Ok(p) => {
                self.dirty = false;
                let mut msg = format!("已保存 → {}", p.display());
                if pruned > 0 {
                    msg.push_str(&format!(" · 已清理 {pruned} 张未引用图片"));
                }
                // 体积提示（> 20MB：基本来自图片）
                if let Ok(md) = std::fs::metadata(&p) {
                    let mb = md.len() as f64 / 1024.0 / 1024.0;
                    if mb > 20.0 {
                        msg.push_str(&format!(
                            " · 工程 {mb:.1} MB，主要来自图片（建议降采样；上限：单张 5MB / 单页 12MB）"
                        ));
                    }
                }
                self.status = msg.into();
            }
            Err(e) => self.status = format!("保存失败：{e}").into(),
        }
        cx.notify();
    }

    /// ③ 导出（⌘S）：直接写到 `<同名>.html`，不弹对话框
    fn save_export_default(&mut self, cx: &mut Context<Self>) {
        let errs = model::validate(&self.deck);
        if !errs.is_empty() {
            self.status = format!("导出失败：{}", errs.join("；")).into();
            cx.notify();
            return;
        }
        let (_, _, html_path) = self.deck_siblings();
        let dir = html_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".into());
        let name = html_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "deck.html".into());
        self.do_export(dir, name, cx);
    }

    /// 弹「选目录 + 改文件名」对话框：导出 HTML 或另存为工程文件
    fn path_dialog(&mut self, mode: PathDialogMode, window: &mut Window, cx: &mut Context<Self>) {
        // 校验不过就别弹对话框
        let errs = model::validate(&self.deck);
        if !errs.is_empty() {
            self.status = format!("导出失败：{}", errs.join("；")).into();
            cx.notify();
            return;
        }

        let dir = self
            .deck_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| ".".into());
        let name = match mode {
            PathDialogMode::Export => store::export_path_for(&self.deck_path),
            PathDialogMode::SaveAs => self.deck_path.clone(),
        }
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "deck".into());
        self.export_dir_input
            .update(cx, |i, cx| i.set_value(dir, window, cx));
        self.export_name_input
            .update(cx, |i, cx| i.set_value(name, window, cx));

        // gpui-pre 下原生 WebView 会盖住同矩形的 GPUI 内容（A1 结论）→ 弹窗期间先隐藏它
        self.set_dialog_open(true, cx);

        let app = cx.entity();
        let dir_input = self.export_dir_input.clone();
        let name_input = self.export_name_input.clone();
        let browse_app = cx.entity();

        window.open_dialog(cx, move |dialog, _, _| {
            let d = dir_input.clone();
            let n = name_input.clone();
            let ba = browse_app.clone();
            let app_ok = app.clone();
            let app_cancel = app.clone();
            let app_close = app.clone();
            dialog
                .on_close(move |_, _window, cx| {
                    // 点弹窗右上角 ✗ / Esc / 点遮罩 关闭时也要恢复 WebView
                    let a = app_close.clone();
                    a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                })
                .title(match mode {
                    PathDialogMode::Export => "导出 HTML",
                    PathDialogMode::SaveAs => "另存为工程文件",
                })
                .w(px(580.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            Label::new(match mode {
                                PathDialogMode::Export => "导出目录",
                                PathDialogMode::SaveAs => "保存目录",
                            })
                            .text_xs(),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(div().flex_1().child(Input::new(&d)))
                                .child(
                                    Button::new("export-browse")
                                        .outline()
                                        .label("浏览…")
                                        .on_click(move |_, _window, cx: &mut gpui_kit::App| {
                                            ba.update(cx, |app, cx| app.browse_export_dir(cx));
                                        }),
                                ),
                        )
                        .child(Label::new("文件名").text_xs())
                        .child(Input::new(&n))
                        .child(
                            Label::new(match mode {
                                PathDialogMode::Export => {
                                    "默认是当前工程所在目录 + <工程名>.html；改名即另存为。"
                                }
                                PathDialogMode::SaveAs => {
                                    "默认是当前工程；改名即另存为新工程，并切换过去。"
                                }
                            })
                            .text_xs(),
                        ),
                )
                .footer({
                    let d2 = d.clone();
                    let n2 = n.clone();
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("path-cancel")
                                .label("取消")
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    window.close_dialog(cx);
                                    app_cancel.update(cx, |app, cx| {
                                        app.set_dialog_open(false, cx);
                                        app.status = "已取消".into();
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("path-ok")
                                .primary()
                                .label(match mode {
                                    PathDialogMode::Export => "导出",
                                    PathDialogMode::SaveAs => "保存",
                                })
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    let dir = d2.read(cx).value().to_string();
                                    let name = n2.read(cx).value().to_string();
                                    window.close_dialog(cx);
                                    app_ok.update(cx, |app, cx| {
                                        match mode {
                                            PathDialogMode::Export => app.do_export(dir, name, cx),
                                            PathDialogMode::SaveAs => app.do_save_as(dir, name, cx),
                                        }
                                        app.set_dialog_open(false, cx);
                                    });
                                }),
                        )
                })
        });
    }

    /// 导入 Markdown 大纲：`# / ## / ###` 各起一页，后面的文字当正文
    fn import_markdown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("导入 Markdown 大纲".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = rx.await;
            this.update_in(cx, |app, window, cx| {
                if let Ok(Ok(Some(paths))) = picked {
                    if let Some(p) = paths.into_iter().next() {
                        if model::is_markdown_file(&p) {
                            app.import_markdown_from(p, window, cx);
                        } else {
                            let name = p
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            app.status =
                                format!("只能导入 .md / .markdown / .txt（选到了 {name}）").into();
                            cx.notify();
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn import_markdown_from(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("读取 {} 失败：{e}", path.display()).into();
                cx.notify();
                return;
            }
        };
        let slides = model::slides_from_markdown_with(&text, &self.active_scheme_id());
        if slides.is_empty() {
            self.status = "没找到标题（需要 # / ## / ### 开头的行）".into();
            cx.notify();
            return;
        }
        let n = slides.len();
        self.deck = Deck {
            meta: model::Meta {
                title: path
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "导入的演示".into()),
                ..Default::default()
            },
            slides,
            ..Default::default()
        };
        self.deck_path = path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join(format!(
                "{}.hppt.json",
                path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "imported".into())
            ));
        self.current = 0;
        self.selected = None;
        self.preview_scheme = self.deck.default_scheme();
        self.dirty = true;
        self.status = format!("已从 {} 导入 {n} 页", path.display()).into();
        self.sync_all_inputs(window, cx);
        self.push_preview(cx);
        cx.notify();
    }

    // ───────────────────── 概要模式（新建 PPT 概要） ─────────────────────

    /// 概要编辑器当前内容
    fn outline_text(&self, cx: &mut Context<Self>) -> String {
        self.outline_input.read(cx).value().to_string()
    }

    /// 切换阶段（阶段条 / ⌘1⌘2⌘3 / 视图菜单都走它）：副作用全部在这里收口
    fn set_stage(&mut self, stage: Stage, window: &mut Window, cx: &mut Context<Self>) {
        if stage == self.stage {
            return;
        }
        match stage {
            Stage::Outline => {
                // ③ → ①：先把编辑壳装回 WebView（离开概要时还要 push_preview）
                if self.in_output() {
                    self.exit_preview(cx);
                }
                self.enter_outline_readback(window, cx);
            }
            Stage::Schema => {
                if self.is_outline() {
                    self.leave_outline_mode(cx);
                } else if self.in_output() {
                    self.exit_preview(cx);
                }
            }
            Stage::Output => {
                if self.is_outline() {
                    self.leave_outline_mode(cx);
                }
                self.enter_preview(cx);
            }
        }
    }

    /// 把概要文本写进编辑器 **并** 同步 `deck.outline`（两处永远是同一份，避免误标脏）
    fn set_outline_editor(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.deck.outline = text.clone();
        self.outline_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
    }

    /// 编辑器 → `deck.outline`：render 里每帧比对（历史栈自带 300ms 合并，不必再加防抖）。
    fn sync_outline_to_deck(&mut self, cx: &mut Context<Self>) {
        if !self.is_outline() {
            return;
        }
        let text = self.outline_input.read(cx).value().to_string();
        if text != self.deck.outline {
            self.deck.outline = text;
            self.dirty = true;
        }
    }

    /// 回读概要：`deck.outline`（非空）→ 同名 `.md`（存在且 deck.outline 为空）→ `outline_from_deck`。
    /// **不动 slides**；回读后若与当前幻灯片对不上，体检行会提示「不同步」。
    fn enter_outline_readback(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_output() {
            self.exit_preview(cx);
        }
        self.stage = Stage::Outline;
        self.outline_msgs.clear();
        self.outline_undo.clear();
        let sibling_md = self.deck_siblings().0;
        let (text, from) = if !self.deck.outline.trim().is_empty() {
            (self.deck.outline.clone(), "deck.outline")
        } else if let Ok(t) = std::fs::read_to_string(&sibling_md) {
            if t.trim().is_empty() {
                (model::outline_from_deck(&self.deck), "从幻灯片反推")
            } else {
                (t, "同名 .md")
            }
        } else {
            (model::outline_from_deck(&self.deck), "从幻灯片反推")
        };
        self.set_outline_editor(text, window, cx);
        self.sync_webview(cx);
        let st = model::outline_stats(&self.outline_text(cx));
        self.status = format!(
            "概要（{}）：{} 页 · 左写 Markdown，右让 AI 改 · 生成演示 ⌘↩",
            from,
            st.pages
        )
        .into();
        cx.notify();
    }

    /// 新建 PPT 概要：进入概要阶段（左 Markdown 编辑器 + 右 AI 对话），预填 3 页骨架
    fn new_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_output() {
            self.exit_preview(cx);
        }
        self.stage = Stage::Outline;
        self.outline_path = None;
        self.outline_msgs.clear();
        self.outline_undo.clear();
        let tpl = model::outline_template().to_string();
        self.set_outline_editor(tpl, window, cx);
        // 原生 WebView 是子视图，会盖住概要界面
        self.sync_webview(cx);
        let st = model::outline_stats(&self.outline_text(cx));
        self.status = format!(
            "新建概要：{} 页 · 左写 Markdown，右让 AI 改 · 生成演示 ⌘↩",
            st.pages
        )
        .into();
        cx.notify();
    }

    /// 阶段① 的概要文本与当前幻灯片是否同步（页数 + 每页标题都对得上）
    fn outline_matches_deck(&self, md: &str) -> bool {
        let titles: Vec<String> = model::slides_from_markdown_with(md, &self.active_scheme_id())
            .into_iter()
            .map(|s| s.short_title_max(40))
            .collect();
        if titles.len() != self.deck.slides.len() {
            return false;
        }
        titles
            .iter()
            .zip(self.deck.slides.iter())
            .all(|(a, b)| *a == b.short_title_max(40))
    }

    /// 退出概要阶段，回到工程（拖拽编辑）视图
    fn leave_outline_mode(&mut self, cx: &mut Context<Self>) {
        if !self.is_outline() {
            return;
        }
        self.stage = Stage::Schema;
        self.sync_webview(cx);
        // 概要阶段期间预览被隐藏，回来时拊一下当前页
        self.push_preview(cx);
        cx.notify();
    }

    /// 概要模式里「导入 .md…」：读文件到编辑器（不直接生成工程）
    fn import_outline_md(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("导入 Markdown 到大纲编辑器".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let picked = rx.await;
            this.update_in(cx, |app, window, cx| {
                if let Ok(Ok(Some(paths))) = picked {
                    if let Some(p) = paths.into_iter().next() {
                        if model::is_markdown_file(&p) {
                            app.load_outline_md(p, window, cx);
                        } else {
                            let name = p
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            app.status =
                                format!("只能导入 .md / .markdown / .txt（选到了 {name}）").into();
                            cx.notify();
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn load_outline_md(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let n = model::outline_heading_count(&text);
                self.set_outline_editor(text, window, cx);
                self.outline_undo.clear();
                self.outline_path = Some(path.clone());
                self.status = format!("已载入概要 {}（{n} 页）", path.display()).into();
                cx.notify();
            }
            Err(e) => {
                self.status = format!("读取 {} 失败：{e}", path.display()).into();
                cx.notify();
            }
        }
    }

    /// 「撤销 AI 改动」：弹回上一条快照
    fn outline_undo_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.outline_undo.pop() {
            Some(prev) => {
                self.set_outline_editor(prev, window, cx);
                self.status = "已撤销 AI 改动".into();
            }
            None => self.status = "没有可撤销的 AI 改动".into(),
        }
        cx.notify();
    }

    /// 同名三件套（`.md` / `.hppt.json` / `.html`）：都在 `deck_path` 的父目录下
    ///
    /// 取名顺序：显式导入过的 `.md` → `deck.outline` 的第一个标题 → 当前工程文件名
    /// （直接打开 `decks/deck.hppt.json` 时就是 `deck.md` / `deck.hppt.json` / `deck.html`）。
    fn deck_siblings(&self) -> (PathBuf, PathBuf, PathBuf) {
        let dir = self
            .deck_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        if let Some(md) = self.outline_path.clone() {
            let stem = md
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let stem = stem
                .trim_end_matches(".md")
                .trim_end_matches(".markdown")
                .trim_end_matches(".txt")
                .to_string();
            return (
                md.clone(),
                md.with_file_name(format!("{stem}.hppt.json")),
                md.with_file_name(format!("{stem}.html")),
            );
        }
        if let Some(title) = model::outline_first_title(&self.deck.outline) {
            let slug = outline_slug(&title);
            return (
                dir.join(format!("{slug}.md")),
                dir.join(format!("{slug}.hppt.json")),
                dir.join(format!("{slug}.html")),
            );
        }
        // 兜底：跟着工程文件名走
        let stem = self
            .deck_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "deck.hppt.json".into());
        let stem = stem.trim_end_matches(".hppt.json").to_string();
        (
            dir.join(format!("{stem}.md")),
            self.deck_path.clone(),
            dir.join(format!("{stem}.html")),
        )
    }

    /// 生成演示（① → ②）：Markdown 概要 → 工程 schema
    ///
    /// 守卫：0 页不放行；当前工程有未保存改动时先弹「覆盖 / 另存为新工程 / 取消」。
    fn generate_deck_from_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let md = self.outline_text(cx);
        let slides = model::slides_from_markdown_with(&md, &self.active_scheme_id());
        if slides.is_empty() {
            self.status = "没找到标题（需要 # / ## / ### 开头）".into();
            cx.notify();
            return;
        }
        // 有手工改动（dirty）且已有幻灯片 → 先问一句，避免把排版冲掉
        if self.dirty && !self.deck.slides.is_empty() {
            self.confirm_regenerate_dialog(window, cx);
            return;
        }
        self.generate_deck_now(window, cx, false);
    }

    /// 覆盖冲突弹窗：覆盖并生成 / 另存为新工程 / 取消
    fn confirm_regenerate_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_dialog_open(true, cx);
        let app = cx.entity();
        let app_close = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let app = app.clone();
            let close = app_close.clone();
            dialog
                .on_close({
                    let close = close.clone();
                    move |_, _window, cx| {
                        let a = close.clone();
                        a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                    }
                })
                .title("当前工程有未保存的手工改动")
                .w(px(460.))
                .child(
                    v_flex()
                        .gap_1()
                        .child(Label::new("重新生成会用手头的概要覆盖幻灯片，手工调过的位置/样式会丢失。").text_sm())
                        .child(
                            Label::new("想保留当前工程就选「另存为新工程」（文件名冲突时自动加 -2、-3）。")
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("regen-cancel")
                                .outline()
                                .label("取消")
                                .on_click({
                                    let close = close.clone();
                                    move |_, window, cx: &mut gpui_kit::App| {
                                        window.close_dialog(cx);
                                        close.update(cx, |app, cx| app.set_dialog_open(false, cx));
                                    }
                                }),
                        )
                        .child(
                            Button::new("regen-new-file")
                                .outline()
                                .label("另存为新工程")
                                .on_click({
                                    let app = app.clone();
                                    let close = close.clone();
                                    move |_, window, cx: &mut gpui_kit::App| {
                                        window.close_dialog(cx);
                                        close.update(cx, |app, cx| app.set_dialog_open(false, cx));
                                        app.update(cx, |app, cx| {
                                            app.pending_generate = Some(true);
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            Button::new("regen-overwrite")
                                .primary()
                                .label("覆盖并生成")
                                .on_click({
                                    let app = app.clone();
                                    let close = close.clone();
                                    move |_, window, cx: &mut gpui_kit::App| {
                                        window.close_dialog(cx);
                                        close.update(cx, |app, cx| app.set_dialog_open(false, cx));
                                        app.update(cx, |app, cx| {
                                            app.pending_generate = Some(false);
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                )
        });
    }

    /// 真正生成：写 `<slug>.md` + `<slug>.hppt.json`，切到 ② 工程阶段
    ///
    /// `unique=true` 时文件名冲突自动追加 `-2`、`-3`（「另存为新工程」）。
    fn generate_deck_now(&mut self, window: &mut Window, cx: &mut Context<Self>, unique: bool) {
        let md = self.outline_text(cx);
        let slides = model::slides_from_markdown_with(&md, &self.active_scheme_id());
        if slides.is_empty() {
            self.status = "没找到标题（需要 # / ## / ### 开头）".into();
            cx.notify();
            return;
        }
        let n = slides.len();
        let slug = outline_slug(model::outline_first_title(&md).as_deref().unwrap_or("演示"));
        let (md_path0, _, _) = self.deck_siblings();
        let mut md_path = md_path0;
        if unique {
            md_path = unique_path(&md_path);
        }
        let stem = md_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| slug.clone());
        let stem = stem
            .trim_end_matches(".md")
            .trim_end_matches(".markdown")
            .trim_end_matches(".txt")
            .to_string();
        let deck_path = md_path.with_file_name(format!("{stem}.hppt.json"));

        let deck = Deck {
            meta: model::Meta {
                title: model::outline_first_title(&md).unwrap_or_else(|| slug.clone()),
                ..Default::default()
            },
            outline: md.clone(),
            slides,
            ..Default::default()
        };
        let errs = model::validate(&deck);
        if !errs.is_empty() {
            self.status = format!("生成的工程没通过校验：{}", errs.join("；")).into();
            cx.notify();
            return;
        }
        // 概要落盘（.md）+ 工程落盘（.hppt.json）
        if let Err(e) = store::save_text_to(&md, &md_path) {
            self.status = format!("概要保存失败：{e}").into();
            cx.notify();
            return;
        }
        match store::save_deck_to(&deck, &deck_path) {
            Ok(p) => {
                // 工程保存了就不再标脏
                self.deck = deck;
                self.deck_path = p.clone();
                self.current = 0;
                self.selected = None;
                self.preview_scheme = self.deck.default_scheme();
                self.dirty = false;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.history_base = self.deck.clone();
                self.outline_path = Some(md_path.clone());
                self.status = format!("已生成 {n} 页演示 → {}（概要 {md}）", p.display(), md = md_path.display()).into();
                self.stage = Stage::Schema;
                self.sync_webview(cx);
                self.sync_all_inputs(window, cx);
                self.push_preview(cx);
            }
            Err(e) => self.status = format!("工程保存失败：{e}").into(),
        }
        cx.notify();
    }

    /// ① 概要阶段的 body：左 Markdown 编辑器 + 右 AI Chat
    fn render_outline_body(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let n_pages = model::outline_heading_count(&self.outline_text(cx));
        let (chat_default, chat_max) = self.chat_panel_width();
        v_flex()
            .id("stage-outline")
            .size_full()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .bg(cx.theme().sidebar)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(Label::new("Markdown 概要").text_sm())
                    .child(
                        Label::new(format!("{n_pages} 页 · 每个 # / ## / ### 标题开一页"))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("outline-import")
                            .outline()
                            .small()
                            .label("导入 .md…")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.import_outline_md(window, cx)
                            })),
                    )
                    .child(
                        Button::new("outline-undo-ai")
                            .outline()
                            .small()
                            .label("撤销 AI 改动")
                            .disabled(self.outline_undo.is_empty())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.outline_undo_ai(window, cx)
                            })),
                    )
                    .child(
                        Button::new("outline-back")
                            .ghost()
                            .small()
                            .label("← 返回工程")
                            .on_click(cx.listener(|this, _, _, cx| this.leave_outline_mode(cx))),
                    )
            )
            .child(
                h_resizable("outline-root")
                    .child(
                        resizable_panel()
                            .size(px(640.))
                            .size_range(px(320.)..px(1600.))
                            .child(
                                v_flex()
                                    .size_full()
                                    .min_h_0()
                                    .p_2()
                                    .gap_1()
                                    .bg(cx.theme().background)
                                    .child(
                                        Label::new("Markdown 概要（AI 会整篇重写这里的内容）")
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .flex_1()
                                            .min_h_0()
                                            .child(
                                                Textarea::new(&self.outline_input)
                                                    .h(relative(1.))
                                                    .w_full(),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(chat_default))
                            .size_range(px(240.)..px(chat_max))
                            .fixed()
                            .child(self.render_chat(cx)),
                    ),
            )
            .child(self.render_outline_stats_bar(cx))
    }

    /// ① 底部「概要体检」一行：页数 / 要点数 / 告警 + 与幻灯片是否同步
    fn render_outline_stats_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.outline_text(cx);
        let st = model::outline_stats(&text);
        let in_sync = self.outline_matches_deck(&text);
        let warn = st.warnings.first().cloned().unwrap_or_default();
        h_flex()
            .id("outline-stats")
            .w_full()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .bg(cx.theme().secondary)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("outline-stats")
                    .ghost()
                    .small()
                    .label(format!("概要体检：{} 页 · {} 要点", st.pages, st.bullets))
                    .tooltip("点一下把体检结果写进状态栏（含提示）")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let text = this.outline_text(cx);
                        let st = model::outline_stats(&text);
                        let sync = if this.outline_matches_deck(&text) {
                            "概要与当前幻灯片一致"
                        } else {
                            "概要与当前幻灯片不同步，需要点「生成演示」"
                        };
                        let extra = if st.warnings.is_empty() {
                            String::new()
                        } else {
                            format!("；{}", st.warnings.join("；"))
                        };
                        this.status = format!(
                            "概要体检：{} 页 · {} 要点 · {sync}{extra}",
                            st.pages, st.bullets
                        )
                        .into();
                        cx.notify();
                    })),
            )
            .when(!warn.is_empty(), |d| {
                d.child(
                    Button::new("outline-warning")
                        .ghost()
                        .small()
                        .label(format!("⚠ {warn}"))
                        .text_color(cx.theme().warning)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let text = this.outline_text(cx);
                            let st = model::outline_stats(&text);
                            this.status = format!(
                                "概要里要修的地方：{}{}",
                                st.warnings.join("；"),
                                if st.warnings.is_empty() { "（没有）" } else { "" }
                            )
                            .into();
                            cx.notify();
                        })),
                )
            })
            .when(!in_sync, |d| {
                d.child(
                    Button::new("outline-sync")
                        .ghost()
                        .small()
                        .label("⚠ 概要与当前幻灯片不同步，点「生成演示」才会生效")
                        .text_color(cx.theme().warning)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.generate_deck_from_outline(window, cx)
                        })),
                )
            })
            .when(in_sync && warn.is_empty(), |d| {
                d.child(
                    Button::new("outline-sync")
                        .ghost()
                        .small()
                        .label("✓ 与当前幻灯片一致")
                        .text_color(cx.theme().muted_foreground)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.status = "概要与当前幻灯片一致：可以直接去 ② 工程继续调排版".into();
                            cx.notify();
                        })),
                )
            })
    }

    fn show_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_dialog_open(true, cx);
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let app = app.clone();
            let app_close = app.clone();
            dialog
                .on_close(move |_, _window, cx| {
                    let a = app_close.clone();
                    a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                })
                .title("快捷键")
                .w(px(400.))
                .child(
                    v_flex()
                        .gap_1()
                        .child(Label::new("⌘1 / ⌘2 / ⌘3  切换阶段：概要 / 工程 / 预览导出").text_sm())
                        .child(Label::new("⌘N  新建文稿").text_sm())
                        .child(Label::new("⌘⇧N  新建 PPT 概要（进入 ① 概要）").text_sm())
                        .child(Label::new("⌘↩  按当前阶段推进：生成演示 / 预览导出").text_sm())
                        .child(Label::new("⌘O  打开工程文件").text_sm())
                        .child(Label::new("⌘S  保存").text_sm())
                        .child(Label::new("⇧⌘S  另存为").text_sm())
                        .child(Label::new("⌘E  导出 HTML").text_sm())
                        .child(Label::new("⌘Z  撤销").text_sm())
                        .child(Label::new("⇧⌘Z  重做").text_sm())
                        .child(Label::new("F5  从当前页放映（导出文件）").text_sm()),
                )
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("shortcuts-ok")
                            .primary()
                            .label("好")
                            .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                window.close_dialog(cx);
                                app.update(cx, |app, cx| app.set_dialog_open(false, cx));
                            }),
                    ),
                )
        });
    }

    fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_dialog_open(true, cx);
        let app = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let app = app.clone();
            let app_close = app.clone();
            dialog
                .on_close(move |_, _window, cx| {
                    let a = app_close.clone();
                    a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                })
                .title("关于 my-hppt-ide")
                .w(px(420.))
                .child(
                    v_flex()
                        .gap_1()
                        .child(Label::new("my-hppt-ide").text_sm())
                        .child(
                            Label::new(format!(
                                "软件版本 v{APP_VERSION} · Schema 版本 v{}",
                                schema_version()
                            ))
                            .text_xs(),
                        )
                        .child(Label::new("HTML 幻灯片编辑器 · 设计模式 + 单文件 HTML 导出").text_xs()),
                )
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("about-ok")
                            .primary()
                            .label("好")
                            .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                window.close_dialog(cx);
                                app.update(cx, |app, cx| app.set_dialog_open(false, cx));
                            }),
                    ),
                )
        });
    }

    /// 原生目录选择器（导出对话框的「浏览…」）
    fn browse_export_dir(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择导出目录".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(p) = paths.into_iter().next() {
                    let dir = p.to_string_lossy().to_string();
                    this.update(cx, |app, cx| {
                        app.pending_export_dir = Some(dir);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 另存为工程文件：写盘并切换当前路径（名字不是 .json 结尾会自动补 `.hppt.json`）
    fn do_save_as(&mut self, dir: String, name: String, cx: &mut Context<Self>) {
        let mut name = name.trim().to_string();
        if name.is_empty() {
            self.status = "另存为失败：文件名为空".into();
            cx.notify();
            return;
        }
        if !name.to_ascii_lowercase().ends_with(".json") {
            name.push_str(".hppt.json");
        }
        let dir = dir.trim();
        let path = if dir.is_empty() {
            PathBuf::from(&name)
        } else {
            PathBuf::from(dir).join(&name)
        };
        let errs = model::validate(&self.deck);
        if !errs.is_empty() {
            self.status = format!("另存为失败：{}", errs.join("；")).into();
            cx.notify();
            return;
        }
        match store::save_deck_to(&self.deck, &path) {
            Ok(p) => {
                self.deck_path = p.clone();
                self.dirty = false;
                self.status = format!("已另存为 → {}", p.display()).into();
            }
            Err(e) => self.status = format!("另存为失败：{e}").into(),
        }
        cx.notify();
    }

    /// 新建文稿：全新 3 页 + 回到默认路径
    fn new_deck_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deck = model::new_deck();
        self.deck_path = store::default_deck_path();
        self.current = 0;
        self.selected = None;
        self.preview_scheme = self.deck.default_scheme();
        self.dirty = false;
        self.status = format!("新建演示（3 页）· {}", self.deck_path.display()).into();
        self.sync_all_inputs(window, cx);
        self.push_preview(cx);
        cx.notify();
    }

    /// 真正写盘：`<dir>/<name>`；名字缺 `.html` 会自动补上
    fn do_export(&mut self, dir: String, name: String, cx: &mut Context<Self>) {
        let dir = dir.trim();
        let mut name = name.trim().to_string();
        if name.is_empty() {
            self.status = "导出失败：文件名为空".into();
            cx.notify();
            return;
        }
        if !name.to_ascii_lowercase().ends_with(".html") {
            name.push_str(".html");
        }
        let path = if dir.is_empty() {
            PathBuf::from(&name)
        } else {
            PathBuf::from(dir).join(&name)
        };

        // 导出 = 正在看的那份：用 preview_scheme，而不是默认方案 theme.mode
        let mode = self.preview_scheme.clone();
        let remember = self.deck.theme.remember && mode == self.deck.default_scheme();
        let html = render::export_document_with_scheme(&self.deck, &mode, remember);
        match store::save_export_to(&html, &path) {
            Ok(p) => {
                self.last_export = Some(p.clone());
                let label = self
                    .deck
                    .scheme_list()
                    .into_iter()
                    .find(|(i, _, _)| *i == mode)
                    .map(|(_, l, _)| l)
                    .unwrap_or_else(|| mode.clone());
                let kb = html.len() / 1024;
                let mut msg = format!("已导出 → {}（{} KB，方案：{label}）", p.display(), kb);
                if kb > 10 * 1024 {
                    let imgs: usize = self.deck.assets.len();
                    msg.push_str(&format!(
                        " · 导出件 {:.1} MB（{} 张图片占大头），建议降采样后重新导出",
                        kb as f64 / 1024.0,
                        imgs
                    ));
                }
                self.status = msg.into();
            }
            Err(e) => self.status = format!("导出失败：{e}").into(),
        }
        cx.notify();
    }

    // ───────────────────── 界面 ─────────────────────

    /// 顶部菜单栏：文件 / 视图 / 帮助
    /// 「放映界面 ⚙」下拉按钮（唯一入口：`③ 预览导出` 顶条）。
    /// 它只影响预览/导出那层的 chrome（进度条、圆点、页码、翻页按钮、目录、提示条）。
    fn render_chrome_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ch = self.deck.chrome.clone();
        let app = cx.entity();
        let open_app = cx.entity();
        Button::new("chrome-config")
            .outline()
            .small()
            .icon(IconName::Settings)
            .label("放映界面")
            .tooltip("放映界面（预览/导出时的进度条、圆点、页码…）")
            .text_color(cx.theme().foreground)
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                let mut menu = menu.item(PopupMenuItem::label("放映界面（六项默认全开）"));
                for (key, text, on) in [
                    ("progress", "顶部进度条", ch.progress),
                    ("dots", "底部翻页圆点", ch.dots),
                    ("counter", "右下角页码", ch.counter),
                    ("nav", "翻页按钮", ch.nav),
                    ("outline", "目录按钮", ch.outline),
                    ("hint", "快捷键提示条", ch.hint),
                ] {
                    let app = app.clone();
                    menu = menu.item(
                        PopupMenuItem::new(text)
                            .checked(on)
                            .on_click(move |_, _, cx| {
                                app.update(cx, |app, cx| app.toggle_chrome(key, cx));
                            }),
                    );
                }
                menu
            })
            .on_open_change(move |open, _, cx| {
                open_app.update(cx, |app, cx| app.set_menu_open(*open, cx));
            })
    }

    fn render_menubar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let zoom = self.preview_zoom;
        let ratio = self.deck.ratio_label();
        let in_preview = self.in_output();
        let stage = self.stage;
        let cur_scheme = self.preview_scheme.clone();
        let scheme_list = self.deck.scheme_list();
        let at_first = self.current == 0;
        let at_last = self.current + 1 >= self.deck.slides.len();
        let only_one = self.deck.slides.len() <= 1;
        // 页面类操作只在 ② 工程阶段可用（概括 / 预览阶段菜单项置灰）
        let page_ops_off = self.stage != Stage::Schema;

        // 方案列表项（视图菜单里：勾选 = 当前方案，也就是 theme.mode）
        let scheme_entries: Vec<(String, bool, String)> = scheme_list
            .iter()
            .map(|(id, label, _)| (id.clone(), id == &cur_scheme, label.clone()))
            .collect();
        let app_for_menu = cx.entity();
        // 菜单展开/收起时通知 App：展开期间要藏起原生 WebView，否则它会盖住菜单浮层
        let open_app_file = cx.entity();
        let open_app_view = cx.entity();
        let open_app_config = cx.entity();

        h_flex()
            .w_full()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .bg(cx.theme().sidebar)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("menu-file")
                    .ghost()
                    .label("文件")
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                        menu.menu("新建文稿", Box::new(NewDeck))
                            .menu("新建 PPT 概要…", Box::new(NewOutline))
                            .menu("打开…", Box::new(OpenDeck))
                            .separator()
                            .menu("保存", Box::new(SaveDeck))
                            .menu("另存为…", Box::new(SaveDeckAs))
                            .separator()
                            .menu_with_disabled("新建页", Box::new(NewSlide), page_ops_off)
                            .menu_with_disabled("删除页", Box::new(DeleteSlide), page_ops_off || only_one)
                            .separator()
                            .menu_with_disabled("上一页", Box::new(PrevSlide), page_ops_off || at_first)
                            .menu_with_disabled("下一页", Box::new(NextSlide), page_ops_off || at_last)
                            .separator()
                            .menu("导入 Markdown 大纲…", Box::new(ImportMarkdown))
                            .separator()
                            .menu("导出 HTML…", Box::new(ExportHtml))
                    })
                    .on_open_change(move |open, _, cx| {
                        open_app_file.update(cx, |app, cx| app.set_menu_open(*open, cx));
                    }),
            )
            .child(
                Button::new("menu-view")
                    .ghost()
                    .label("视图")
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                        let entries = scheme_entries.clone();
                        let app0 = app_for_menu.clone();
                        let canvas_off = stage != Stage::Schema;
                        let mut menu = menu
                            .menu_with_check("① 概要", stage == Stage::Outline, Box::new(StageOutline))
                            .menu_with_check("② 工程（拖拽编辑）", stage == Stage::Schema, Box::new(StageSchema))
                            .menu_with_check("③ 预览导出", stage == Stage::Output, Box::new(StagePreview))
                            .separator()
                            .menu_with_check("预览放映（导出效果）", in_preview, Box::new(TogglePreview))
                            .separator()
                            .item(PopupMenuItem::new("画布 16:9（1280×720）").checked(ratio == "16:9").disabled(canvas_off).action(Box::new(Ratio169)))
                            .item(PopupMenuItem::new("画布 4:3（1024×768）").checked(ratio == "4:3").disabled(canvas_off).action(Box::new(Ratio43)))
                            .separator()
                            .item(PopupMenuItem::new("适应窗口").checked(zoom == 0.0).disabled(canvas_off).action(Box::new(ZoomFit)))
                            .item(PopupMenuItem::new("100%").checked((zoom - 1.0).abs() < 0.01).disabled(canvas_off).action(Box::new(Zoom100)))
                            .item(PopupMenuItem::new("150%").checked((zoom - 1.5).abs() < 0.01).disabled(canvas_off).action(Box::new(Zoom150)))
                            .separator()
                            .item(PopupMenuItem::label("外观方案"));
                        for (id, checked, text) in entries {
                            let app = app0.clone();
                            let sid = id.clone();
                            menu = menu.item(
                                PopupMenuItem::new(text).checked(checked).on_click(move |_, _, cx| {
                                    app.update(cx, |app, cx| app.set_scheme(&sid, cx));
                                }),
                            );
                        }
                        menu
                    })
                    .on_open_change(move |open, _, cx| {
                        open_app_view.update(cx, |app, cx| app.set_menu_open(*open, cx));
                    }),
            )
            .child(
                Button::new("menu-config")
                    .ghost()
                    .label("配置")
                    .dropdown_menu_with_anchor(Anchor::BottomLeft, |menu, _, _| {
                        menu.item(
                            PopupMenuItem::new("大模型配置…").on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(ModelConfig), cx);
                            }),
                        )
                        .item(
                            PopupMenuItem::new("提示词配置…").on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(PromptConfig), cx);
                            }),
                        )
                    })
                    .on_open_change(move |open, _, cx| {
                        open_app_config.update(cx, |app, cx| app.set_menu_open(*open, cx));
                    }),
            )
    }

    fn render_slides(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .gap_2()
            .p_2()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(Label::new(format!("幻灯片 · {}", self.deck.slides.len())).text_sm())
            .child(
                v_flex()
                    .id("slide-list")
                    .flex_1()
                    .min_h_0()
                    .gap_1()
                    .overflow_y_scrollbar()
                    .children(self.deck.slides.iter().enumerate().map(|(i, s)| {
                        let active = i == self.current;
                        // 左对齐 + 单行最多 10 个字（超出省略）；完整标题留给无障碍与事件
                        let num = format!("{}.", i + 1);
                        let title = s.short_title_max(10);
                        Button::new(SharedString::from(format!("slide-{i}")))
                            .ghost()
                            .w_full()
                            .when(active, |b| b.outline())
                            .accessibility_label(format!("{num} {title}"))
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .items_center()
                                    .gap_1()
                                    .child(Label::new(num).text_xs().flex_shrink_0())
                                    .child(
                                        Label::new(title)
                                            .text_sm()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate(),
                                    ),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_slide(i, window, cx)
                            }))
                    })),
            )
    }

    /// 顶部「配置 → 大模型配置…」弹窗：接口地址 / API Key / 模型 / 系统提示词
    /// 「配置 → 大模型配置…」：接口地址 / API Key / 模型（提示词在「提示词配置…」里）
    /// 配置弹窗里的档案操作
    fn ai_profile_apply(&mut self, action: AiProfileAction, window: &mut Window, cx: &mut Context<Self>) {
        // 1) 先把输入框里正在编辑的值收进「当前生效档案」（切走也不会丢）
        let (base_url, key, model) = (
            self.cfg_base_input.read(cx).value().trim().to_string(),
            self.cfg_key_input.read(cx).value().trim().to_string(),
            self.cfg_model_input.read(cx).value().trim().to_string(),
        );
        {
            let cfg = self.ai_store.active_mut();
            cfg.base_url = base_url;
            cfg.model = model;
            if !key.is_empty() {
                cfg.api_key = key;
            }
        }
        match action {
            AiProfileAction::Switch(name) => {
                if self.ai_store.set_active(&name) {
                    self.status = format!("当前生效配置：{name}").into();
                }
            }
            AiProfileAction::New => {
                let cur = self.ai_store.active().clone();
                let n = self.ai_store.add_copy(&cur, "配置");
                self.status = format!("已新建配置 {n} 并设为生效").into();
            }
            AiProfileAction::Delete => {
                let name = self.ai_store.active_name();
                self.status = if self.ai_store.remove(&name) {
                    format!("已删除配置 {name}").into()
                } else {
                    "至少要留一条配置，删不掉".into()
                };
            }
        }
        let _ = store::save_store(&self.ai_store);
        // 2) 把（新的）生效配置回填到输入框（API Key 仍然不回显）
        let cfg = self.ai_store.active().clone();
        self.cfg_base_input
            .update(cx, |i, cx| i.set_value(cfg.base_url.clone(), window, cx));
        self.cfg_model_input
            .update(cx, |i, cx| i.set_value(cfg.model.clone(), window, cx));
        let ph = key_placeholder(&cfg.api_key);
        self.cfg_key_input.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.set_placeholder(ph, window, cx);
        });
        cx.notify();
    }

    fn ai_config_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cfg = self.ai_store.active().clone();
        self.cfg_base_input
            .update(cx, |i, cx| i.set_value(cfg.base_url.clone(), window, cx));
        // API Key **绝不**回填到输入框：界面只显示打码串，真 Key 复制不出来。
        // 输入框留空 = 保持现有 Key；输入新值 = 覆盖。
        let key_placeholder = key_placeholder(&cfg.api_key);
        self.cfg_key_input.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.set_placeholder(key_placeholder.clone(), window, cx);
        });
        self.cfg_model_input
            .update(cx, |i, cx| i.set_value(cfg.model.clone(), window, cx));

        self.set_dialog_open(true, cx);
        let app_save = cx.entity();
        let app_cancel = cx.entity();
        let base = self.cfg_base_input.clone();
        let key = self.cfg_key_input.clone();
        let model = self.cfg_model_input.clone();
        let store_view = app_save.clone();

        window.open_dialog(cx, move |dialog, _win, cx| {
            // 每帧从 App 读当前档案表（切档案后 cx.notify 就会重建这几个按钮）
            let store_now = store_view.read(cx).ai_store.clone();
            let (b, k, m) = (base.clone(), key.clone(), model.clone());
            let (b2, k2, m2) = (base.clone(), key.clone(), model.clone());
            let app_save = app_save.clone();
            let app_cancel = app_cancel.clone();
            let app_close = app_save.clone();
            dialog
                .on_close(move |_, _window, cx| {
                    // 点弹窗右上角 ✗ / Esc / 点遮罩 关闭时也要恢复 WebView
                    let a = app_close.clone();
                    a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                })
                .title("大模型配置")
                .w(px(560.))
                .child({
                    // 配置档案：点一下切换生效的那条；可新建（复制当前）/ 删除
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_2()
                                .child(
                                    Label::new(format!(
                                        "配置档案（当前生效：{}）",
                                        store_now.active_name()
                                    ))
                                    .text_xs(),
                                )
                                .child(div().flex_1())
                                .child(
                                    Button::new("cfg-prof-new")
                                        .ghost()
                                        .small()
                                        .label("＋ 新建（复制当前）")
                                        .on_click({
                                            let app = app_save.clone();
                                            move |_, window, cx: &mut gpui_kit::App| {
                                                let a = app.clone();
                                                a.update(cx, |app: &mut App, cx| {
                                                    app.ai_profile_apply(
                                                        AiProfileAction::New,
                                                        window,
                                                        cx,
                                                    )
                                                });
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("cfg-prof-del")
                                        .ghost()
                                        .small()
                                        .label("删除当前")
                                        .on_click({
                                            let app = app_save.clone();
                                            move |_, window, cx: &mut gpui_kit::App| {
                                                let a = app.clone();
                                                a.update(cx, |app: &mut App, cx| {
                                                    app.ai_profile_apply(
                                                        AiProfileAction::Delete,
                                                        window,
                                                        cx,
                                                    )
                                                });
                                            }
                                        }),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .gap_1()
                                .children(store_now.profiles.iter().enumerate().map(|(ix, p)| {
                                    let name = p.name.clone();
                                    let is_on = p.name == store_now.active;
                                    let app = app_save.clone();
                                    Button::new(SharedString::from(format!("cfg-prof-{ix}")))
                                        .small()
                                        .when(is_on, |b| b.primary())
                                        .when(!is_on, |b| b.outline())
                                        .label(name.clone())
                                        .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                            let a = app.clone();
                                            let n = name.clone();
                                            a.update(cx, |app: &mut App, cx| {
                                                app.ai_profile_apply(
                                                    AiProfileAction::Switch(n.clone()),
                                                    window,
                                                    cx,
                                                )
                                            });
                                        })
                                })),
                        )
                })
                .child(
                    v_flex()
                        .gap_2()
                        .child(Label::new("接口地址（OpenAI 兼容，自动拼 /chat/completions）").text_xs())
                        .child(Input::new(&b))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_2()
                                .child(Label::new("API Key").text_xs())
                                .child(div().flex_1())
                                .child(
                                    Button::new("cfg-clear-key")
                                        .ghost()
                                        .small()
                                        .label("清除已保存的 Key")
                                        .on_click({
                                            let app = app_save.clone();
                                            move |_, window, cx: &mut gpui_kit::App| {
                                                window.close_dialog(cx);
                                                let a = app.clone();
                                                a.update(cx, |app, cx| {
                                                    app.pending_clear_key = true;
                                                    app.set_dialog_open(false, cx);
                                                    cx.notify();
                                                });
                                            }
                                        }),
                                ),
                        )
                        .child(Input::new(&k))
                        .child(Label::new("模型").text_xs())
                        .child(Input::new(&m)),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("cfg-cancel")
                                .label("取消")
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    window.close_dialog(cx);
                                    let a = app_cancel.clone();
                                    a.update(cx, |app, cx| {
                                        app.set_dialog_open(false, cx);
                                        app.status = "已取消".into();
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("cfg-save")
                                .primary()
                                .label("保存")
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    window.close_dialog(cx);
                                    let (base_url, typed_key, model) = (
                                        b2.read(cx).value().trim().to_string(),
                                        k2.read(cx).value().trim().to_string(),
                                        m2.read(cx).value().trim().to_string(),
                                    );
                                    let a = app_save.clone();
                                    a.update(cx, |app, cx| {
                                        // 只改这三项，三段提示词原样保留
                                        {
                                            let cfg = app.ai_store.active_mut();
                                            cfg.base_url = base_url;
                                            // 输入框留空 = 保持现有 Key（界面上的掩码串绝不写回）
                                            if !typed_key.is_empty() {
                                                cfg.api_key = typed_key;
                                            }
                                            cfg.model = model;
                                        }
                                        match store::save_store(&app.ai_store) {
                                            Ok(p) => {
                                                app.status = format!("大模型配置已保存 → {}", p.display()).into()
                                            }
                                            Err(e) => app.status = format!("配置保存失败：{e}").into(),
                                        }
                                        app.set_dialog_open(false, cx);
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        });
    }

    /// 「配置 → 提示词配置…」：系统 / 概要 / 工程三段提示词（各自可恢复默认）
    fn prompt_config_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cfg = self.ai_store.active().clone();
        self.cfg_sys_prompt_input
            .update(cx, |i, cx| i.set_value(cfg.system_prompt.clone(), window, cx));
        self.cfg_outline_prompt_input
            .update(cx, |i, cx| i.set_value(cfg.outline_prompt.clone(), window, cx));
        self.cfg_deck_prompt_input
            .update(cx, |i, cx| i.set_value(cfg.deck_prompt.clone(), window, cx));

        self.set_dialog_open(true, cx);
        let app_save = cx.entity();
        let app_cancel = cx.entity();
        let sys = self.cfg_sys_prompt_input.clone();
        let op = self.cfg_outline_prompt_input.clone();
        let dp = self.cfg_deck_prompt_input.clone();

        window.open_dialog(cx, move |dialog, _, _| {
            let (s1, o1, d1) = (sys.clone(), op.clone(), dp.clone());
            let (s2, o2, d2) = (sys.clone(), op.clone(), dp.clone());
            let app_save = app_save.clone();
            let app_cancel = app_cancel.clone();
            let app_close = app_save.clone();

            // 一段提示词 = 标题行（含「恢复默认」）+ 多行输入框
            let row = |title: &'static str,
                       reset_id: &'static str,
                       default_text: &'static str,
                       input: Entity<TextareaState>,
                       height: f32| {
                let for_reset = input.clone();
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .child(Label::new(title).text_xs())
                            .child(div().flex_1())
                            .child(
                                Button::new(reset_id)
                                    .ghost()
                                    .small()
                                    .label("恢复默认")
                                    .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                        let i = for_reset.clone();
                                        i.update(cx, |i, cx| i.set_value(default_text, window, cx));
                                    }),
                            ),
                    )
                    .child(Textarea::new(&input).h(px(height)).w_full())
            };

            dialog
                .on_close(move |_, _window, cx| {
                    let a = app_close.clone();
                    a.update(cx, |app, cx| app.set_dialog_open(false, cx));
                })
                .title("提示词配置")
                .w(px(680.))
                .child(
                    v_flex()
                        .gap_2()
                        .child(row(
                            "系统提示词（全局，两个阶段都带）",
                            "cfg-reset-system-prompt",
                            store::DEFAULT_SYSTEM_PROMPT,
                            s1,
                            56.,
                        ))
                        .child(row(
                            "概要提示词（① 概要：润色 Markdown 概要）",
                            "cfg-reset-outline-prompt",
                            store::DEFAULT_OUTLINE_PROMPT,
                            o1,
                            88.,
                        ))
                        .child(row(
                            "工程提示词（② 工程：按 schema 美化布局 / 颜色 / 样式 / 交互）",
                            "cfg-reset-deck-prompt",
                            store::DEFAULT_DECK_PROMPT,
                            d1,
                            110.,
                        )),
                )
                .footer(
                    h_flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("prompt-cfg-cancel")
                                .label("取消")
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    window.close_dialog(cx);
                                    let a = app_cancel.clone();
                                    a.update(cx, |app, cx| {
                                        app.set_dialog_open(false, cx);
                                        app.status = "已取消".into();
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("prompt-cfg-save")
                                .primary()
                                .label("保存")
                                .on_click(move |_, window, cx: &mut gpui_kit::App| {
                                    window.close_dialog(cx);
                                    let (sys_t, op_t, dp_t) = (
                                        s2.read(cx).value().to_string(),
                                        o2.read(cx).value().to_string(),
                                        d2.read(cx).value().to_string(),
                                    );
                                    let a = app_save.clone();
                                    a.update(cx, |app, cx| {
                                        // 只改三段提示词，接口地址 / API Key / 模型原样保留
                                        {
                                            let cfg = app.ai_store.active_mut();
                                            cfg.system_prompt = sys_t;
                                            cfg.outline_prompt = op_t;
                                            cfg.deck_prompt = dp_t;
                                        }
                                        match store::save_store(&app.ai_store) {
                                            Ok(p) => {
                                                app.status = format!("提示词已保存 → {}", p.display()).into()
                                            }
                                            Err(e) => app.status = format!("提示词保存失败：{e}").into(),
                                        }
                                        app.set_dialog_open(false, cx);
                                        cx.notify();
                                    });
                                }),
                        ),
                )
        });
    }

    /// AI Chat：把输入框里的内容作为用户消息追加，并生成一条回复    /// AI Chat：把输入框里的内容作为用户消息追加，并生成一条回复
    ///
    /// 目前没有接入模型 —— `chat_reply()` 里是占位回复，替换那个函数即可接真实 API。
    /// 回车 / 点「发送」：读输入框 → 清空 → 走 `send_chat_text`
    fn send_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        // 上一条还在等回复：不发、也不清空输入框（点推荐 tag 也是这个口径，不会白丢文字）
        if self.chat_busy {
            self.status = "上一条还在回复中，等它回来再发".into();
            cx.notify();
            return;
        }
        self.chat_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.send_chat_text(text, cx);
    }

    /// 发送一条文本：输入框和「推荐提示词 tag」（点一下直接当用户输入发出去）都走这里
    fn send_chat_text(&mut self, text: String, cx: &mut Context<Self>) {
        if text.trim().is_empty() || self.chat_busy {
            return; // 上一条还在等回复时不重复发
        }
        // 概要模式走自己的消息列表与上下文（协议不同：markdown 重写 vs ops 改稿）
        let outline = self.is_outline();
        if outline {
            self.outline_msgs.push(ChatMsg {
                role: ChatRole::User,
                text,
            });
        } else {
            self.chat_msgs.push(ChatMsg {
                role: ChatRole::User,
                text,
            });
        }
        // 刚发出去：面板底部显示「AI 正在思考…」，清掉上一次的「已回复」提示，滚到底
        self.chat_busy = true;
        self.chat_reply_note = "".into();
        self.chat_scroll.scroll_to_bottom();

        let cfg = self.ai_store.active().clone();
        if cfg.api_key.trim().is_empty() || cfg.model.trim().is_empty() {
            let msg = ChatMsg {
                role: ChatRole::Assistant,
                text: "（未配置大模型）点顶部「配置 → 大模型配置…」填好接口地址 / API Key / 模型名后再发。"
                    .into(),
            };
            if outline {
                self.outline_msgs.push(msg);
            } else {
                self.chat_msgs.push(msg);
            }
            self.chat_busy = false;
            self.chat_reply_note = "未发送：还没配置大模型".into();
            self.chat_scroll.scroll_to_bottom();
            cx.notify();
            return;
        }

        // 带上下文：把已有的对话一起发过去
        let src = if outline {
            &self.outline_msgs
        } else {
            &self.chat_msgs
        };
        let history: Vec<(String, String)> = src
            .iter()
            .filter_map(|m| {
                let role = match m.role {
                    ChatRole::User => "user",
                    ChatRole::Assistant => "assistant",
                    ChatRole::Notice => return None, // 面板提示不发模型
                };
                Some((role.to_string(), m.text.clone()))
            })
            .collect();

        // 上下文：概要模式 = 概要协议 + 当前 Markdown；工程模式 = Schema + 全部 Slide
        let context = if outline {
            Some(build_outline_context(
                &self.deck,
                &self.active_scheme_id(),
                &cfg.outline_prompt,
                &self.outline_text(cx),
            ))
        } else {
            // ② 的 Schema 上下文**始终自动注入**（没有开关）
            Some(build_chat_context(
                &self.deck,
                self.current,
                &self.chat_ctx_elements,
                &cfg.deck_prompt,
                &self.active_scheme_id(),
            ))
        };

        self.status = "AI 正在思考…".into();
        let task = cx.background_spawn(async move { call_model(&cfg, context.as_deref(), &history) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            this.update_in(cx, |app: &mut Self, window, cx| {
                let text = match res {
                    Ok(t) => t,
                    Err(e) => format!("（调用模型失败）{e}"),
                };
                if app.is_outline() {
                    // 概要模式：回复里的 ```markdown 块整篇替换编辑器内容
                    let cur = app.outline_text(cx);
                    let (shown, notice, replaced) = apply_outline_reply(&cur, &text);
                    let note_now = reply_note(&shown);
                    if let Some(new_md) = replaced {
                        app.outline_undo.push(cur);
                        app.outline_input
                            .update(cx, |s, cx| s.set_value(new_md, window, cx));
                    }
                    app.outline_msgs.push(ChatMsg {
                        role: ChatRole::Assistant,
                        text: shown,
                    });
                    if let Some(n) = notice {
                        app.outline_msgs.push(ChatMsg {
                            role: ChatRole::Notice,
                            text: n.clone(),
                        });
                        app.status = n.into();
                    } else {
                        app.status = "AI 已回复".into();
                    }
                    app.chat_busy = false;
                    app.chat_reply_note = note_now;
                    app.chat_scroll.scroll_to_bottom();
                    cx.notify();
                    return;
                }
                // 回复里带 ```json {"ops":[…]} ``` 就直接改内存里的 deck（所见即所得）
                let cur = app.current;
                let scheme_before = app.deck.default_scheme();
                let (shown, notice, changed) = apply_reply_ops(&mut app.deck, cur, &text);
                let note_now = reply_note(&shown);
                app.chat_msgs.push(ChatMsg {
                    role: ChatRole::Assistant,
                    text: shown,
                });
                if let Some(n) = notice {
                    app.chat_msgs.push(ChatMsg {
                        role: ChatRole::Notice,
                        text: n,
                    });
                }
                if changed {
                    app.dirty = true;
                    app.pending_style_sync = true; // 选中元素可能被改了，render 里回填输入框
                    // ops 可能改了 css/js/transition/autoplay/meta → render 里回填这些输入框
                    app.pending_load_sync = true;
                    // delete_slide 可能把当前页删了 → 夹到有效范围
                    if app.current >= app.deck.slides.len() {
                        app.current = app.deck.slides.len().saturating_sub(1);
                    }
                    // ops 可能切了默认方案（set_scheme / set_theme.mode）→ 预览也要跟着换
                    if app.deck.default_scheme() != scheme_before {
                        app.preview_scheme = app.deck.default_scheme();
                    }
                    app.push_preview(cx);
                    app.status = "AI 已改稿（内存已更新，未保存）".into();
                } else {
                    app.status = "AI 已回复".into();
                }
                app.chat_busy = false;
                app.chat_reply_note = note_now;
                app.chat_scroll.scroll_to_bottom();
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// 右侧：AI Chat 面板（消息列表 + 输入框）
    ///
    /// 面板块在两个阶段复用，只有「标题 / 协议 / 空态文案」不同：
    /// ① 概要 = 整篇重写 Markdown；② 工程 = `ops` JSON 改稿。③ 预览导出阶段不显示。
    fn render_chat(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let outline = self.is_outline();
        let msgs = if outline {
            self.outline_msgs.clone()
        } else {
            self.chat_msgs.clone()
        };
        // 滚动区：gpui 自己的 overflow_y_scroll + 我们自己的 ScrollHandle
        // （gpui-component 的 overflow_y_scrollbar 会另建内部 handle，`chat_scroll.scroll_to_bottom()` 就不生效了）
        let list = if msgs.is_empty() {
            // 空列表就留白（不显示占位文案）
            v_flex().size_full().min_h_0().into_any_element()
        } else {
            v_flex()
                .id("chat-list")
                .size_full()
                .min_h_0()
                .w_full()
                .gap_2()
                .track_scroll(&self.chat_scroll)
                .overflow_y_scroll()
                .children(msgs.iter().enumerate().map(|(ix, m)| match m.role {
                    ChatRole::Notice => v_flex()
                        .w_full()
                        .items_center()
                        .child(
                            Label::new(m.text.clone())
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .into_any_element(),
                    role => {
                        let (who, bg, fg) = match role {
                            ChatRole::User => ("你", cx.theme().accent, cx.theme().accent_foreground),
                            _ => (
                                "AI",
                                cx.theme().secondary,
                                cx.theme().secondary_foreground,
                            ),
                        };
                        let is_ai = role == ChatRole::Assistant;
                        // 气泡用 SelectableText：可拖动选中并 ⌘C 复制
                        let inner = div()
                            .id(SharedString::from(format!("chat-bubble-{ix}")))
                            .w_full()
                            .p_2()
                            .rounded_md()
                            .text_sm()
                            .text_color(fg)
                            .bg(bg)
                            .child(SelectableText::new(
                                SharedString::from(format!("chat-text-{ix}")),
                                m.text.clone(),
                            ));
                        // 回复太长：气泡最高 300px，超出内部滚动（带滚动条）
                        // 每个气泡给独立 id，否则同一个调用点创建的多条回复会共用一份滚动位置
                        let bubble = if is_ai {
                            inner
                                .max_h(px(300.))
                                .overflow_y_scrollbar()
                                .id(SharedString::from(format!("chat-scroll-{ix}")))
                                .into_any_element()
                        } else {
                            inner.into_any_element()
                        };
                        v_flex()
                            .w_full()
                            .gap_1()
                            .items_start()
                            .child(Label::new(who).text_xs().text_color(cx.theme().muted_foreground))
                            .child(bubble)
                            .into_any_element()
                    }
                }))
                .into_any_element()
        };

        v_flex()
            .size_full()
            .gap_2()
            .p_3()
            .bg(cx.theme().background)
            .border_l_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .when(!outline, |d| {
                        d.child(
                            Button::new("chat-collapse")
                                .ghost()
                                .small()
                                .label("▾")
                                .tooltip("折叠 AI Chat（把空间让给画布）")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_panel(SidePanel::Chat, cx)
                                })),
                        )
                    })
                    .child(Label::new(if outline { "AI 辅助改概要" } else { "AI Chat" }).text_sm())
                    .child(div().flex_1())
                    .child(
                        Button::new("chat-clear")
                            .ghost()
                            .small()
                            .label("清空")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.is_outline() {
                                    this.outline_msgs.clear();
                                } else {
                                    this.chat_msgs.clear();
                                    this.chat_ctx_elements.clear();
                                }
                                cx.notify();
                            })),
                    ),
            )
            // 顶部「上下文」Tag：只保留最新一个，可点 × 移除
            .when(!outline && !self.chat_ctx_elements.is_empty(), |el| {
                let id0 = self.chat_ctx_elements[0].clone();
                let brief = element_brief(&self.deck, &id0);
                let tag_text = format!("{id0} · {brief}");
                let id_rm = id0.clone();
                el.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(
                            Label::new("上下文")
                                .text_xs()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            gpui_kit::component::tag::Tag::secondary()
                                .rounded_full()
                                .child(
                                    Label::new(tag_text)
                                        .text_xs()
                                        .text_color(cx.theme().secondary_foreground),
                                ),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new("ctx-clear")
                                .ghost()
                                .small()
                                .label("×")
                                .tooltip("移除上下文（清空）")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.chat_ctx_elements.clear();
                                    this.status = format!("已移除 AI 上下文：{id_rm}").into();
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .w(Scrollbar::width())
                            .child(
                                Scrollbar::vertical(&self.chat_scroll)
                                    .viewport_from_layout()
                                    .max_fps(60),
                            ),
                    ),
            )
            .when(
                self.chat_busy || !self.chat_reply_note.is_empty(),
                |el| {
                    el.child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap_2()
                            .child(
                                Label::new(if self.chat_busy {
                                    "AI 正在思考…".to_string()
                                } else {
                                    self.chat_reply_note.to_string()
                                })
                                .text_xs()
                                .text_color(if self.chat_busy {
                                    cx.theme().foreground
                                } else {
                                    cx.theme().muted_foreground
                                }),
                            ),
                    )
                },
            )
            // 推荐提示词：文字 + tag（点一下直接当用户输入发出去）
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        Label::new("可以试试")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .flex_wrap()
                            .gap_1()
                            .children(
                                (if outline {
                                    OUTLINE_SUGGESTIONS.as_slice()
                                } else {
                                    DECK_SUGGESTIONS.as_slice()
                                })
                                .iter()
                                .enumerate()
                                .map(|(ix, text)| {
                                    let text = *text;
                                    let sid = SharedString::from(format!(
                                        "chat-sug-{}-{ix}",
                                        if outline { "outline" } else { "deck" }
                                    ));
                                    div()
                                        .id(sid)
                                        .cursor_pointer()
                                        .child(
                                            gpui_kit::component::tag::Tag::secondary()
                                                .rounded_full()
                                                .child(
                                                    Label::new(text)
                                                        .text_xs()
                                                        .text_color(
                                                            cx.theme().secondary_foreground,
                                                        ),
                                                ),
                                        )
                                        .on_click(cx.listener(
                                            move |this, _, window, cx| {
                                                // 当作真实输入：登记到输入框 + 走发送流程
                                                this.chat_input.update(cx, |s, cx| {
                                                    s.set_value(text.to_string(), window, cx)
                                                });
                                                this.send_chat(window, cx);
                                            },
                                        ))
                                }),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(Input::new(&self.chat_input))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .child(
                                Button::new("chat-send")
                                    .primary()
                                    .label("发送")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.send_chat(window, cx)
                                    })),
                            ),
                    ),
            )
    }

    /// **已不使用**：旧的右侧「文档 / 元素 / 放映」三页签面板。
    /// 三阶段流程里它的职责被拆开了 —— 元素几何/文字在 ② 的「属性 / 控制台」，
    /// 放映界面六项在 ③ 的 ⚙ 菜单，版式/过渡/自动播放仍留在 `App` 字段里。
    /// 保留代码是为了需要时能重新挂回 UI（见 `design/designs/three-stage-flow.md` §5.2）。
    #[allow(dead_code)]
    fn render_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = self.right_tab;
        let tab_btn = |id: &'static str, key: u8, label: &'static str, cx: &mut Context<Self>| {
            Button::new(id)
                .when(tab == key, |b| b.primary())
                .when(tab != key, |b| b.outline())
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.right_tab = key;
                    cx.notify();
                }))
        };

        let body = v_flex().gap_2().flex_1().child(match self.right_tab {
            1 => self.render_tab_element(cx).into_any_element(),
            2 => self.render_show_controls(cx).into_any_element(),
            _ => self.render_tab_doc(cx).into_any_element(),
        });

        v_flex()
            .size_full()
            .gap_2()
            .p_3()
            .bg(cx.theme().background)
            .border_l_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .gap_1()
                    .child(tab_btn("tab-doc", 0, "文档", cx))
                    .child(tab_btn("tab-el", 1, "元素", cx))
                    .child(tab_btn("tab-show", 2, "放映", cx)),
            )
            .child(body)
    }

    /// 标签 0：文档级（标题 / 正文 / 备注 / 版式 / 加元素）
    fn render_tab_doc(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let layout_now = self
            .deck
            .slides
            .get(self.current)
            .map(|s| s.layout.clone())
            .unwrap_or_default();

        v_flex()
            .gap_2()
            .child(Label::new("标题").text_xs())
            .child(Input::new(&self.title_input))
            .child(Label::new("正文").text_xs())
            .child(Input::new(&self.body_input))
            .child(Label::new("演讲者备注").text_xs())
            .child(Input::new(&self.notes_input))
            .child(Label::new("版式").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .children(model::LAYOUTS.iter().map(|(key, name)| {
                        let key = *key;
                        let active = key == layout_now;
                        Button::new(SharedString::from(format!("layout-{key}")))
                            .when(active, |b| b.primary())
                            .when(!active, |b| b.outline())
                            .label(*name)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_layout(key, window, cx)
                            }))
                    })),
            )
            .child(Label::new("加元素").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("add-text")
                            .outline()
                            .icon(IconName::Plus)
                            .label("文本")
                            .on_click(cx.listener(|this, _, _, cx| this.add_element("text", cx))),
                    )
                    .child(
                        Button::new("add-shape")
                            .outline()
                            .icon(IconName::Plus)
                            .label("矩形")
                            .on_click(cx.listener(|this, _, _, cx| this.add_element("shape", cx))),
                    )
                    .child(
                        Button::new("add-image")
                            .outline()
                            .icon(IconName::Plus)
                            .label("图片")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_image_element(window, cx)
                            })),
                    ),
            )
    }

    /// 标签 1：选中元素（信息 / 层级 / 行为 / CSS / 命名样式）
    fn render_tab_element(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(self.render_selection(cx))
            .child(Label::new("元素样式（CSS 属性名）").text_xs())
            .child(Input::new(&self.style_input))
            .child(Label::new("命名样式（类）").text_xs())
            .child(Input::new(&self.classes_input))
            .child(Label::new("步骤").text_xs())
            .child(Input::new(&self.step_input))
            .child(
                Button::new("el-focusable")
                    .when(
                        self.selected_element().map(|e| e.focusable).unwrap_or(false),
                        |b| b.primary(),
                    )
                    .when(
                        !self.selected_element().map(|e| e.focusable).unwrap_or(false),
                        |b| b.outline(),
                    )
                    .label(if self.selected_element().map(|e| e.focusable).unwrap_or(false) {
                        "可聚焦：开"
                    } else {
                        "可聚焦：关"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_focusable(cx))),
            )
            .child(Label::new("点击行为").text_xs())
            .child(Input::new(&self.action_input))
    }

    /// S6：页步骤模式 / 过渡 / 自动播放 / chrome / 主题
    fn render_show_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let slide = self.deck.slides.get(self.current);
        let step_mode = slide.map(|s| s.step_mode.clone()).unwrap_or_default();
        let spotlight = slide.map(|s| s.spotlight).unwrap_or(false);
        let t = &self.deck.transition;
        let ap = &self.deck.autoplay;
        let ch = &self.deck.chrome;
        let th = &self.deck.theme;
        let cur_scheme = self.preview_scheme.clone();
        let scheme_list = self.deck.scheme_list();
        // 当前方案里 h1-grad 的覆盖处于哪个预设（没覆盖 → grad）
        let title_style_preset = {
            let s = self
                .deck
                .scheme(&cur_scheme)
                .and_then(|s| s.styles.get("h1-grad").cloned())
                .unwrap_or_default();
            let bg = s.get("background").cloned().unwrap_or_default();
            if s.get("-webkit-text-stroke").map(|v| v != "0").unwrap_or(false) {
                "stroke".to_string()
            } else if bg.contains("var(--accent)") {
                "chip".to_string()
            } else if bg.contains("linear-gradient") {
                "grad".to_string()
            } else {
                "solid".to_string()
            }
        };

        let mode_btn = |key: &'static str, label: &'static str, cx: &mut Context<Self>| {
            let active = step_mode == key || (key == "none" && step_mode.is_empty());
            Button::new(SharedString::from(format!("stepmode-{key}")))
                .when(active, |b| b.primary())
                .when(!active, |b| b.outline())
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.set_step_mode(key, cx)))
        };

        v_flex()
            .gap_1()
            // 页
            .child(Label::new("本页步骤模式").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .child(mode_btn("none", "无", cx))
                    .child(mode_btn("reveal", "逐个", cx))
                    .child(mode_btn("focus", "聚焦", cx)),
            )
            .child(
                Button::new("spotlight")
                    .when(spotlight, |b| b.primary())
                    .when(!spotlight, |b| b.outline())
                    .label(if spotlight { "聚光灯：开" } else { "聚光灯：关" })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_spotlight(cx))),
            )
            // 过渡
            .child(Label::new("过渡类型").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .children(
                        [("fade", "淡入"), ("slide-y", "纵滑"), ("slide-x", "横滑"), ("none", "无")]
                            .into_iter()
                            .map(|(key, label)| {
                                let active = t.kind == key;
                                Button::new(SharedString::from(format!("trans-{key}")))
                                    .when(active, |b| b.primary())
                                    .when(!active, |b| b.outline())
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_transition_type(key, cx)
                                    }))
                            }),
                    ),
            )
            .child(Input::new(&self.trans_input))
            .child(
                Button::new("trans-aware")
                    .when(t.direction_aware, |b| b.primary())
                    .when(!t.direction_aware, |b| b.outline())
                    .label(if t.direction_aware { "方向感：开" } else { "方向感：关" })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_transition_aware(cx))),
            )
            // 自动播放
            .child(Label::new("自动播放").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("ap-enabled")
                            .when(ap.enabled, |b| b.primary())
                            .when(!ap.enabled, |b| b.outline())
                            .label(if ap.enabled { "启用：开" } else { "启用：关" })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_autoplay("enabled", cx))),
                    )
                    .child(
                        Button::new("ap-start")
                            .when(ap.auto_start, |b| b.primary())
                            .when(!ap.auto_start, |b| b.outline())
                            .label(if ap.auto_start { "自动开始：开" } else { "自动开始：关" })
                            .on_click(
                                cx.listener(|this, _, _, cx| this.toggle_autoplay("autoStart", cx)),
                            ),
                    ),
            )
            .child(Input::new(&self.auto_input))
            // chrome（分两行，避免横向溢出）
            .child(Label::new("放映界面").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .children(
                        [
                            ("progress", "进度", ch.progress),
                            ("dots", "圆点", ch.dots),
                            ("counter", "计数", ch.counter),
                        ]
                        .into_iter()
                        .map(|(key, label, on)| {
                            Button::new(SharedString::from(format!("chrome-{key}")))
                                .when(on, |b| b.primary())
                                .when(!on, |b| b.outline())
                                .label(label)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.toggle_chrome(key, cx)),
                                )
                        }),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .children(
                        [
                            ("nav", "翻页", ch.nav),
                            ("outline", "目录", ch.outline),
                            ("hint", "提示", ch.hint),
                        ]
                        .into_iter()
                        .map(|(key, label, on)| {
                            Button::new(SharedString::from(format!("chrome-{key}")))
                                .when(on, |b| b.primary())
                                .when(!on, |b| b.outline())
                                .label(label)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.toggle_chrome(key, cx)),
                                )
                        }),
                    ),
            )
            // 外观方案（点一下 = 切换并写回 theme.mode）
            .child(Label::new("外观方案").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .flex_wrap()
                    .children(scheme_list.iter().map(|(id, label, _)| {
                        let active = id == &cur_scheme;
                        let sid = id.clone();
                        Button::new(SharedString::from(format!("scheme-{id}")))
                            .when(active, |b| b.primary())
                            .when(!active, |b| b.outline())
                            .label(label.clone())
                            .on_click(cx.listener(move |this, _, _, cx| this.set_scheme(&sid, cx)))
                    })),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("scheme-copy")
                            .outline()
                            .label("复制")
                            .on_click(cx.listener(|this, _, _, cx| this.copy_scheme(cx))),
                    )
                    .child(
                        Button::new("scheme-del")
                            .outline()
                            .label("删除")
                            .on_click(cx.listener(|this, _, _, cx| this.delete_scheme(cx))),
                    ),
            )
            .child(Label::new(format!("当前方案：{cur_scheme}")).text_xs())
            // 标题样式预设（写当前方案的 styles["h1-grad"]）
            .child(Label::new("标题样式（本方案）").text_xs())
            .child(
                h_flex()
                    .gap_1()
                    .children(
                        [("grad", "渐变"), ("solid", "纯色"), ("stroke", "描边"), ("chip", "色块")]
                            .into_iter()
                            .map(|(key, label)| {
                                let on = title_style_preset == key;
                                Button::new(SharedString::from(format!("title-{key}")))
                                    .when(on, |b| b.primary())
                                    .when(!on, |b| b.outline())
                                    .label(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_title_style(key, cx)
                                    }))
                            }),
                    ),
            )
            // 主题开关（放映壳记住选择）
            .child(
                Button::new("theme-remember")
                    .when(th.remember, |b| b.primary())
                    .when(!th.remember, |b| b.outline())
                    .label(if th.remember { "记住切换：开" } else { "记住切换：关" })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme_remember(cx))),
            )
    }

    /// 选中元素面板：id / 位置尺寸 / 删除 / 层级
    fn render_selection(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let info = self.selected_element().map(|e| {
            (
                e.id.clone(),
                format!("x {}  y {}   {}×{}", e.frame.x, e.frame.y, e.frame.w, e.frame.h),
                match &e.props {
                    model::Props::Text { text, size, .. } => {
                        format!("text · {}px · {}", size, text.chars().take(10).collect::<String>())
                    }
                    model::Props::Shape { fill, .. } => format!("shape · {fill}"),
                    model::Props::Table { rows, header, .. } => {
                        format!("table · {} 行 × {} 列", rows.len(), header.len().max(1))
                    }
                    model::Props::Image { src, fit, .. } => {
                        format!("image · {} · {fit}", image::short_src(src))
                    }
                },
            )
        });

        v_flex()
            .gap_1()
            .child(Label::new("选中元素").text_xs())
            .child(match info {
                Some((id, frame, kind)) => v_flex()
                    .gap_1()
                    .child(Label::new(id).text_xs())
                    .child(Label::new(frame).text_xs())
                    .child(Label::new(kind).text_xs()),
                None => v_flex().child(Label::new("未选中（点预览里的元素）").text_xs()),
            })
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        Button::new("del-el")
                            .outline()
                            .label("删除")
                            .on_click(cx.listener(|this, _, _, cx| this.delete_selected(cx))),
                    )
                    .child(
                        Button::new("el-up")
                            .outline()
                            .label("上移")
                            .on_click(cx.listener(|this, _, _, cx| this.move_selected(1, cx))),
                    )
                    .child(
                        Button::new("el-down")
                            .outline()
                            .label("下移")
                            .on_click(cx.listener(|this, _, _, cx| this.move_selected(-1, cx))),
                    ),
            )
    }
    /// 下方面板：选中元素属性（文本框→文字可改 / 方框→X Y W H 可改）+ CSS / JS 命令台
    fn render_console(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sel = self.selected_element().map(|e| {
            let kind = match &e.props {
                model::Props::Text { .. } => "text",
                model::Props::Shape { .. } => "shape",
                model::Props::Table { .. } => "table",
                model::Props::Image { .. } => "image",
            };
            (
                e.id.clone(),
                kind,
                matches!(e.props, model::Props::Text { .. }),
                matches!(e.props, model::Props::Image { .. }),
            )
        });

        let el_block = match sel {
            None => v_flex()
                .child(
                    Label::new("选中元素：未选中（点预览里的元素）")
                        .text_xs()
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element(),
            Some((id, kind, is_text, is_image)) => {
                let mut col = v_flex().w_full().gap_1().child(
                    Label::new(format!("选中元素：{id} · {kind}")).text_sm(),
                );
                if is_text {
                    col = col.child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(Label::new("文字").text_xs())
                            .child(div().w_full().child(Textarea::new(&self.el_text_input))),
                    );
                }
                let field = |name: &'static str, input: &Entity<InputState>| {
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(Label::new(name).text_xs())
                        .child(div().w(px(88.)).child(Input::new(input)))
                };
                col = col.child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(field("X", &self.el_x_input))
                        .child(field("Y", &self.el_y_input))
                        .child(field("W", &self.el_w_input))
                        .child(field("H", &self.el_h_input)),
                );
                if is_image {
                    col = col.child(self.render_image_block(cx));
                }
                col.into_any_element()
            }
        };

        v_flex()
            .id("console")
            .size_full()
            .gap_2()
            .p_3()
            .overflow_y_scrollbar()
            .bg(cx.theme().background)
            .border_t_1()
            .border_color(cx.theme().border)
            .child(el_block)
            // 选中元素的增删与层级：以前只在已下线的 render_inspector 里有，活面板补上
            // （否则在 ② 里根本没法删元素 —— 图片/文字/形状都不行；画布里也能按 Delete）
            .when(self.selected.is_some(), |d| {
                d.child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(
                            Button::new("console-del-el")
                                .outline()
                                .small()
                                .label("删除元素")
                                .on_click(cx.listener(|this, _, _, cx| this.delete_selected(cx))),
                        )
                        .child(
                            Button::new("console-el-up")
                                .outline()
                                .small()
                                .label("上移一层")
                                .on_click(cx.listener(|this, _, _, cx| this.move_selected(1, cx))),
                        )
                        .child(
                            Button::new("console-el-down")
                                .outline()
                                .small()
                                .label("下移一层")
                                .on_click(cx.listener(|this, _, _, cx| this.move_selected(-1, cx))),
                        ),
                )
            })
            // 加元素（活的下方面板里的入口；工具栏 `＋元素 ▾` 也有一份）
            .child(
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(Label::new("加元素").text_xs())
                    .child(
                        Button::new("console-add-text")
                            .outline()
                            .small()
                            .label("文本")
                            .on_click(cx.listener(|this, _, _, cx| this.add_element("text", cx))),
                    )
                    .child(
                        Button::new("console-add-shape")
                            .outline()
                            .small()
                            .label("矩形")
                            .on_click(cx.listener(|this, _, _, cx| this.add_element("shape", cx))),
                    )
                    .child(
                        Button::new("console-add-image")
                            .outline()
                            .small()
                            .label("图片…")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_image_element(window, cx)
                            })),
                    ),
            )
            .child(Label::new("样式 / 脚本").text_sm())
            .child(
                h_flex()
                    .gap_1()
                    .child(div().flex_1().child(Input::new(&self.css_input)))
                    .child(
                        Button::new("apply-css")
                            .outline()
                            .label("应用 CSS")
                            .on_click(cx.listener(|this, _, _, cx| this.apply_css(cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(div().flex_1().child(Input::new(&self.js_input)))
                    .child(
                        Button::new("run-js")
                            .primary()
                            .icon(IconName::Play)
                            .label("运行 JS")
                            .on_click(cx.listener(|this, _, _, cx| this.run_script(cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(div().w(px(180.)).child(Input::new(&self.class_name_input)))
                    .child(div().flex_1().child(Input::new(&self.class_css_input)))
                    .child(
                        Button::new("save-class")
                            .outline()
                            .label("保存为类")
                            .on_click(cx.listener(|this, _, _, cx| this.save_class(cx))),
                    ),
            )
            .child(
                Label::new(format!(
                    "已有样式类：{}",
                    if self.deck.styles.is_empty() {
                        "（无）".to_string()
                    } else {
                        self.deck.styles.keys().cloned().collect::<Vec<_>>().join("  ")
                    }
                ))
                .text_xs(),
            )
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 选中变化可能来自 IPC（那边拿不到 Window），回填输入框放到 render 里做
        if self.pending_style_sync {
            self.pending_style_sync = false;
            self.sync_style_input(window, cx);
        }
        if self.pending_load_sync {
            self.pending_load_sync = false;
            self.sync_all_inputs(window, cx);
            self.push_preview(cx);
        }
        if let Some(dir) = self.pending_export_dir.take() {
            self.export_dir_input
                .update(cx, |i, cx| i.set_value(dir, window, cx));
        }
        // ① 概要编辑器 → deck.outline（内容层真相；历史栈自带 300ms 合并）
        self.sync_outline_to_deck(cx);
        // 弹窗里确认过「覆盖并生成 / 另存为新工程」：在这里真正执行（有 Window）
        if let Some(unique) = self.pending_generate.take() {
            self.generate_deck_now(window, cx, unique);
        }
        // 弹窗里点了「清除已保存的 Key」：清掉并落盘
        if self.pending_clear_key {
            self.pending_clear_key = false;
            self.ai_store.active_mut().api_key.clear();
            self.status = match store::save_store(&self.ai_store) {
                Ok(p) => format!("已清除 API Key → {}", p.display()).into(),
                Err(e) => format!("清除失败：{e}").into(),
            };
            cx.notify();
        }
        // 撤销/重做：只要内存里的 deck 和上次入栈的状态不一样，就安排一步历史
        // （停手 300ms 才算一步：连续敲字合成一次；不论改动来自哪个入口）
        if self.deck != self.history_base {
            self.commit_history_soon(cx);
        }
        // 标题跟着当前文件走（每帧设置开销可忽略，避免各处忘记同步）
        self.set_window_title(window);
        // 窗口宽度：AI Chat 面板按它算 30% 默认 / 50% 上限
        self.win_w = f32::from(window.bounds().size.width);
        // 三个阶段共用一套外壳：菜单栏 + 阶段条 + Body + 状态栏
        v_flex()
            .id("app")
            .size_full()
            .on_action(cx.listener(|this, _: &StageOutline, window, cx| {
                this.set_stage(Stage::Outline, window, cx)
            }))
            .on_action(cx.listener(|this, _: &StageSchema, window, cx| {
                this.set_stage(Stage::Schema, window, cx)
            }))
            .on_action(cx.listener(|this, _: &StagePreview, window, cx| {
                this.set_stage(Stage::Output, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PromptConfig, window, cx| {
                this.prompt_config_dialog(window, cx)
            }))
            .on_action(cx.listener(|this, _: &AddTextElement, _, cx| this.add_element("text", cx)))
            .on_action(cx.listener(|this, _: &AddShapeElement, _, cx| this.add_element("shape", cx)))
            .on_action(cx.listener(|this, _: &AddImageElement, window, cx| {
                this.add_image_element(window, cx)
            }))
            .on_action(cx.listener(|this, _: &NewDeck, window, cx| {
                this.new_deck_action(window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenDeck, window, cx| this.open_dialog(window, cx)))
            .on_action(cx.listener(|this, _: &SaveDeck, _, cx| this.save(cx)))
            .on_action(cx.listener(|this, _: &SaveDeckAs, window, cx| {
                this.path_dialog(PathDialogMode::SaveAs, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ExportHtml, window, cx| {
                this.path_dialog(PathDialogMode::Export, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ImportMarkdown, window, cx| {
                this.import_markdown(window, cx)
            }))
            .on_action(cx.listener(|this, _: &NewOutline, window, cx| {
                this.new_outline(window, cx)
            }))
            .on_action(cx.listener(|this, _: &GenerateDeck, window, cx| {
                this.generate_deck_from_outline(window, cx)
            }))
            .on_action(cx.listener(|this, _: &Ratio169, _, cx| {
                this.set_canvas_ratio(model::RATIO_16_9.1, model::RATIO_16_9.2, cx)
            }))
            .on_action(cx.listener(|this, _: &Ratio43, _, cx| {
                this.set_canvas_ratio(model::RATIO_4_3.1, model::RATIO_4_3.2, cx)
            }))
            .on_action(cx.listener(|this, _: &ZoomFit, _, cx| this.set_preview_zoom(0.0, cx)))
            .on_action(cx.listener(|this, _: &Zoom100, _, cx| this.set_preview_zoom(1.0, cx)))
            .on_action(cx.listener(|this, _: &Zoom150, _, cx| this.set_preview_zoom(1.5, cx)))
            .on_action(cx.listener(|this, _: &ThemeDark, _, cx| this.set_theme_mode("dark", cx)))
            .on_action(cx.listener(|this, _: &ThemeLight, _, cx| this.set_theme_mode("light", cx)))
            .on_action(cx.listener(|this, _: &NewSlide, window, cx| this.add_slide(window, cx)))
            .on_action(cx.listener(|this, _: &DeleteSlide, window, cx| {
                this.delete_slide(window, cx)
            }))
            .on_action(cx.listener(|this, _: &PrevSlide, window, cx| {
                let i = this.current.saturating_sub(1);
                this.select_slide(i, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextSlide, window, cx| {
                let i = (this.current + 1).min(this.deck.slides.len().saturating_sub(1));
                this.select_slide(i, window, cx)
            }))
            .on_action(cx.listener(|this, _: &TogglePreview, _, cx| this.toggle_preview(cx)))
            .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &Redo, _, cx| this.redo(cx)))
            .on_action(cx.listener(|this, _: &Shortcuts, window, cx| this.show_shortcuts(window, cx)))
            .on_action(cx.listener(|this, _: &About, window, cx| this.show_about(window, cx)))
            .on_action(
                cx.listener(|this, _: &ModelConfig, window, cx| this.ai_config_dialog(window, cx)),
            )
            // 文本选择层：画在所有内容之上，SelectableText 的选中高亮与复制靠它
            .child(TextSelectionLayer)
            .child(self.render_menubar(cx))
            .child(self.render_stage_bar(cx))
            .child(match self.stage {
                Stage::Outline => self.render_outline_body(cx).into_any_element(),
                Stage::Schema => self.render_schema_body(cx).into_any_element(),
                Stage::Output => self.render_output_body(cx).into_any_element(),
            })
            .child(self.render_status_bar(cx))
            .into_any_element()
    }
}

impl App {
    /// AI Chat 面板宽度：默认 30% 窗口宽，最大可拖到 50%（窗口变宽时跟着变）
    fn chat_panel_width(&self) -> (f32, f32) {
        let w = if self.win_w > 1.0 { self.win_w } else { 1180. };
        let default = (w * 0.30).clamp(240., 780.);
        let max = (w * 0.50).max(default + 40.);
        (default, max)
    }

    /// 折叠/展开 ② 的「控制台」或「AI Chat」面板
    fn toggle_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        match panel {
            SidePanel::Console => self.console_collapsed = !self.console_collapsed,
            SidePanel::Chat => self.chat_collapsed = !self.chat_collapsed,
        }
        cx.notify();
    }

    /// 面板标题条（折叠时只剩它）：`▾ 属性 / 控制台` / `▸ AI Chat`
    fn render_panel_toggle(&self, panel: SidePanel, cx: &mut Context<Self>) -> impl IntoElement {
        let (collapsed, id, title) = match panel {
            SidePanel::Console => (
                self.console_collapsed,
                "console-toggle",
                "属性 / 控制台",
            ),
            SidePanel::Chat => (self.chat_collapsed, "chat-toggle", "AI Chat"),
        };
        h_flex()
            .w_full()
            .items_center()
            .gap_1()
            .px_1()
            .py_1()
            .child(
                Button::new(id)
                    .ghost()
                    .small()
                    .label(format!(
                        "{} {title}",
                        if collapsed { "▸" } else { "▾" }
                    ))
                    .tooltip(if collapsed {
                        "展开面板"
                    } else {
                        "折叠面板（把空间让给画布）"
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_panel(panel, cx))),
            )
    }

    /// ② 画布的工具栏：撤销 · 重做 ｜ 页面 ▾ ｜ ＋元素 ▾ ｜ 比例 ▾ ｜ 缩放 ▾
    /// （主按钮「预览导出 ▶」在阶段条右侧，不在这里重复；chrome 设置在 ③）
    fn render_canvas_toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let only_one = self.deck.slides.len() <= 1;
        let at_first = self.current == 0;
        let at_last = self.current + 1 >= self.deck.slides.len();
        let selected = self.selected.is_some();

        let fg = cx.theme().foreground;
        let menu_btn = |id: &'static str, text: String| {
            Button::new(id)
                .small()
                .ghost()
                .label(text)
                .text_color(fg)
        };
        // 下拉菜单里的项统一走 Action（和菜单栏同一套 Action，不会走偏）
        let page_items = vec![
            ("新建页 ⌘M".to_string(), "new-slide", false),
            ("删除页".to_string(), "delete-slide", only_one),
            ("上一页 ⌥⌘←".to_string(), "prev-slide", at_first),
            ("下一页 ⌥⌘→".to_string(), "next-slide", at_last),
        ];
        h_flex()
            .id("canvas-toolbar")
            .w_full()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("undo")
                    .ghost()
                    .icon(IconName::Undo)
                    .tooltip("撤销（⌘Z）")
                    .text_color(cx.theme().foreground)
                    .disabled(self.undo_stack.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
            )
            .child(
                Button::new("redo")
                    .ghost()
                    .icon(IconName::Redo)
                    .tooltip("重做（⇧⌘Z）")
                    .text_color(cx.theme().foreground)
                    .disabled(self.redo_stack.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
            )
            .child(div().w(px(8.)))
            .child(
                menu_btn("page-menu", "页面 ▾".to_string()).dropdown_menu_with_anchor(
                    Anchor::BottomLeft,
                    move |menu, _, _| {
                        let mut menu = menu;
                        for (text, action, disabled) in page_items.clone() {
                            let act = match action {
                                "new-slide" => Box::new(NewSlide) as Box<dyn gpui::Action>,
                                "delete-slide" => Box::new(DeleteSlide),
                                "prev-slide" => Box::new(PrevSlide),
                                _ => Box::new(NextSlide),
                            };
                            menu = menu.menu_with_disabled(text, act, disabled);
                        }
                        menu
                    },
                ),
            )
            .child(
                menu_btn("el-menu", "＋元素 ▾".to_string()).dropdown_menu_with_anchor(
                    Anchor::BottomLeft,
                    move |menu, _, _| {
                        menu.menu_with_disabled(
                            "文本",
                            Box::new(AddTextElement) as Box<dyn gpui::Action>,
                            false,
                        )
                        .menu_with_disabled("形状", Box::new(AddShapeElement), false)
                        .menu_with_disabled("图片…", Box::new(AddImageElement), false)
                    },
                ),
            )
            .child(div().flex_1())
            .child(
                Label::new(if selected {
                    "选中元素可拖动 / 缩放手柄 / Delete 删除"
                } else {
                    "点画布里的元素 → 可拖动 / 缩放 / Delete 删除"
                })
                .text_xs()
                .text_color(cx.theme().muted_foreground),
            )
    }

    /// ② 工程阶段的 body：幻灯片列表 | 画布（WebView 实时拖拽）| AI Chat
    fn render_schema_body(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // 面板尺寸是「首次布局」时定下的（`resizable_panel::size` 只写 initial_size），
        // 所以折叠/展开时给可拖拽组换一个 id：相当于重新初始化布局，新尺寸才会生效。
        let console_collapsed = self.console_collapsed;
        let chat_collapsed = self.chat_collapsed;
        // AI Chat 面板：默认 30% 窗口宽，最大 50%
        let (chat_default, chat_max) = self.chat_panel_width();
        v_flex()
            .id("body")
            .w_full()
            .flex_1()
            .min_h_0()
            .child(
                h_resizable(SharedString::from(format!(
                        "root-{chat_collapsed}-{console_collapsed}"
                    )))
                    .child(
                        resizable_panel()
                            .size(px(220.))
                            .size_range(px(180.)..px(360.))
                            .fixed()
                            .child(self.render_slides(cx)),
                    )
                    .child(
                        v_resizable(SharedString::from(format!(
                                "center-{console_collapsed}"
                            )))
                            .child(
                                resizable_panel().child(
                                    v_flex()
                                        .size_full()
                                        .min_h_0()
                                        .child(self.render_canvas_toolbar(cx))
                                        .child(self.render_preview_slot(cx)),
                                ),
                            )
                            .child(
                                resizable_panel()
                                    .size(px(if console_collapsed { 36. } else { 210. }))
                                    .size_range(px(36.)..px(380.))
                                    .when(console_collapsed, |p| p.fixed())
                                    .child(
                                        v_flex()
                                            .size_full()
                                            .min_h_0()
                                            .child(self.render_panel_toggle(
                                                SidePanel::Console,
                                                cx,
                                            ))
                                            .when(!console_collapsed, |d| {
                                                d.child(
                                                    div()
                                                        .flex_1()
                                                        .min_h_0()
                                                        .child(self.render_console(cx)),
                                                )
                                            }),
                                    ),
                            )
                            .into_any_element(),
                    )
                    .child(
                        resizable_panel()
                            .size(px(if chat_collapsed { 110. } else { chat_default }))
                            .size_range(px(110.)..px(chat_max))
                            .fixed()
                            .child(if chat_collapsed {
                                div()
                                    .size_full()
                                    .child(self.render_panel_toggle(SidePanel::Chat, cx))
                                    .into_any_element()
                            } else {
                                self.render_chat(cx).into_any_element()
                            }),
                    ),
            )
    }

    /// 三阶段共用的一条状态栏
    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        StatusBar::new()
            .left(Label::new(self.status.clone()).text_xs())
            .right(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        Label::new(match self.stage {
                            Stage::Outline => {
                                let pages = model::outline_heading_count(
                                    &self.outline_input.read(cx).value(),
                                );
                                format!("{} 阶段 · 概要 {} 页", self.stage.label(), pages)
                            }
                            _ => format!(
                                "{} 阶段 · {} 页 · 第 {} 页 · 方案：{}{}",
                                self.stage.label(),
                                self.deck.slides.len(),
                                self.current + 1,
                                self.preview_scheme,
                                if self.dirty { " · 未保存" } else { "" }
                            ),
                        })
                        .text_xs(),
                    )
                    .child(
                        Label::new(version_line())
                            .text_xs()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )    }

    /// 阶段条：① 概要 ── ② 工程 ── ③ 预览导出；右侧放「本阶段主按钮」
    fn render_stage_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cur = self.stage;
        let can_output = !self.deck.slides.is_empty();
        // ① 的守卫：概要有至少 1 页才允许「生成演示」
        let pages = model::outline_stats(&self.outline_text(cx)).pages;
        let can_generate = pages > 0;
        let deck_name = self
            .deck_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "未命名".into());
        let outline_name = self
            .outline_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "未落盘".into());

        let cell = |stage: Stage, id: &'static str, text: String, enabled: bool| {
            let active = stage == cur;
            Button::new(id)
                .small()
                .when(active, |b| b.primary())
                .when(!active, |b| b.ghost())
                .label(text)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_stage(stage, window, cx)
                }))
        };

        h_flex()
            .id("stage-bar")
            .w_full()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(cell(
                Stage::Outline,
                "stage-outline",
                format!("① 概要 · {outline_name}"),
                true,
            ))
            .child(Label::new("──").text_xs().text_color(cx.theme().muted_foreground))
            .child(cell(
                Stage::Schema,
                "stage-schema",
                format!("② 工程 · {deck_name}"),
                true,
            ))
            .child(Label::new("──").text_xs().text_color(cx.theme().muted_foreground))
            .child(cell(
                Stage::Output,
                "stage-output-btn",
                format!("③ 预览导出 · {}", if can_output { "可导出" } else { "先写概要" }),
                can_output,
            ))
            .child(div().flex_1())
            .child(match cur {
                Stage::Outline => Button::new("stage-primary")
                    .primary()
                    .small()
                    .label(if can_generate {
                        format!("生成演示 ▶ ⌘↩（{pages} 页）")
                    } else {
                        "生成演示 ▶（先写 `## 标题`）".to_string()
                    })
                    .disabled(!can_generate)
                    .tooltip(if can_generate {
                        "按概要生成幻灯片工程（⌘↩）"
                    } else {
                        "概要里还没有标题页：写一行 `## 标题` 就能开一页"
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.generate_deck_from_outline(window, cx)
                    }))
                    .into_any_element(),
                Stage::Schema => Button::new("stage-primary")
                    .primary()
                    .small()
                    .label("预览导出 ▶ ⌘3")
                    .on_click(cx.listener(|this, _, _, cx| this.enter_preview(cx)))
                    .into_any_element(),
                Stage::Output => Button::new("stage-primary")
                    .primary()
                    .small()
                    .label("导出 HTML… ⌘E")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.path_dialog(PathDialogMode::Export, window, cx)
                    }))
                    .into_any_element(),
            })
    }
}

/// 机器可读的工程 Schema（`docs/deck.schema.json`），编译时内嵌，运行时无需依路径。
const DECK_SCHEMA_JSON: &str = include_str!("../../docs/deck.schema.json");

/// 软件版本：来自 `Cargo.toml` 的 `version`（单一真相，改 Cargo.toml 即可）
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 工程 Schema 版本：读 `docs/deck.schema.json` 根级的 `"version"`，和 Schema 文件本身单一真相
pub fn schema_version() -> &'static str {
    static CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            serde_json::from_str::<serde_json::Value>(DECK_SCHEMA_JSON)
                .ok()
                .and_then(|v| v["version"].as_str().map(str::to_string))
                .unwrap_or_else(|| "?".into())
        })
        .as_str()
}

/// 「v0.1.0 · Schema v0.1.0」：状态栏 / 关于 / 聊天上下文行共用
fn version_line() -> String {
    format!("v{APP_VERSION} · Schema v{}", schema_version())
}

/// 上下文总长度上限（字符）：超了只截末尾并标明，避免把请求撑爆。
/// ① 概要对话的「推荐提示词」（文字 + tag 形式，点一下直接当作输入发出去）
pub const OUTLINE_SUGGESTIONS: [&str; 5] = [
    "优化和润色",
    "补上首页和尾页",
    "按章节拆成更多页",
    "把标题改成结论句",
    "压缩到 6 页以内",
];

/// ② 工程对话的「推荐提示词」（同上）
pub const DECK_SUGGESTIONS: [&str; 5] = [
    "整体美化排版",
    "按主题规范统一配色与字号",
    "调整留白和栅格",
    "精简特效、突出结论",
    "检查交互与步骤",
];

const CHAT_CONTEXT_MAX_CHARS: usize = 160_000;

/// 去掉 JSON 里的无意义空白（字符串内部不动），减少 token。
fn minify_json(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let (mut in_str, mut esc) = (false, false);
    for c in src.chars() {
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

/// 压缩版 Schema（只算一次）
fn compact_deck_schema() -> &'static str {
    static CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| minify_json(DECK_SCHEMA_JSON)).as_str()
}

/// 在整个 deck 里按 id 找元素（连带它所在的 Slide 下标与 id）
fn find_element<'a>(
    deck: &'a Deck,
    id: &str,
) -> Option<(usize, &'a model::Slide, &'a model::Element)> {
    for (i, s) in deck.slides.iter().enumerate() {
        if let Some(el) = s.elements.iter().find(|e| e.id == id) {
            return Some((i, s, el));
        }
    }
    None
}

/// 元素的一句话描述：文本框 → 文字前 16 字；方框/表格 → 尺寸
fn element_brief(deck: &Deck, id: &str) -> String {
    let Some((_, _, el)) = find_element(deck, id) else {
        return "（未找到）".into();
    };
    match &el.props {
        model::Props::Text { text, .. } => {
            let one = text.replace('\n', " ");
            let t = one.trim();
            if t.is_empty() {
                "text（空）".into()
            } else {
                format!("text「{}」", truncate_chars(t, 16))
            }
        }
        model::Props::Shape { .. } => format!(
            "shape {}×{}",
            fmt_num(el.frame.w),
            fmt_num(el.frame.h)
        ),
        model::Props::Table { rows, .. } => format!("table {}行×{}列", rows.len(), rows.first().map(|r| r.len()).unwrap_or(0)),
        // 图片：只给短标签 + 模式 + 原始尺寸（**绝不把 base64 写进上下文**）
        model::Props::Image { src, fit, nat, .. } => {
            let nat_txt = if nat.len() == 2 {
                format!(" nat={}×{}", fmt_num(nat[0]), fmt_num(nat[1]))
            } else {
                String::new()
            };
            format!("image src={} fit={fit}{nat_txt}", image::short_src(src))
        }
    }
}

/// 把「最新上下文」写进列表：**清空旧的、只留这一个**（返回 true = 换成了新的）
fn keep_only_ctx(ctx: &mut Vec<String>, id: &str) -> bool {
    let same = ctx.len() == 1 && ctx[0] == id;
    ctx.clear();
    ctx.push(id.to_string());
    !same
}

/// 「✓ AI 已回复 · 128 字」：面板底部的收尾提示（回复完成后显示，发新消息时清掉）
fn reply_note(shown: &str) -> SharedString {
    let n = shown.chars().filter(|c| !c.is_whitespace()).count();
    format!("✓ AI 已回复 · {n} 字").into()
}

/// 概要模式协议：告诉模型它可以直接整篇重写大纲
const OUTLINE_GUIDE: &str = r#"【概要改稿协议】
你在帮用户写一份 PPT 概要（Markdown）。约定：
- 层级就是页面结构：`# 主标题` 只用于首页（封面）与尾页；`## 章节名` 是**章节页**；`### 页标题` 是**章节下的独立 Slide**。
  每个标题后到下一个标题之间的文字是该页内容（每行一条）。
- **首页（封面）**：第一页用 `# 标题`，紧随其后的写法决定封面元素（对照参考件首页）：
  -  `` `kicker` ``（整行用反引号包起来，≤14 字，如 `技术分享 · 2026`）→ 顶部 badge（accent 小字）
  -  `> 副标题`（一行，≤20 字）→ lead 副标题（说明这份 PPT 讲什么）
  -  `- 标签`（0–3 条：部门 / 场合 / 日期）→ 底部一排 tag
- **章节页（`## 章节名`）**：自动生成大号序号（01 / 02 …）+ 章节标题 + tag 行；可跟一行 `> 导语` 和 0–3 条 `- 标签`。
- **章节下的独立 Slide（`### 页标题`）**：下面每行 `- 要点` 一条，一页只讲一件事；内容多就多开几个 `###`，不要为了压页数而合并或删减。
- **尾页**：最后一页写 `# THANKS`（或 谢谢 / 感谢 / 谢谢观看 / Q&A）+ `> 感谢观看`（一行），会生成 closing 尾页。
- **主标题样式匹配**：只有 `#` 是主标题（自动套当前主题的 `titleStyle`：`grad` 主题渐变、`solid` 主题纯色，
  渐变端点取主题变量 `--fg/--accent/--violet`）；`##` / `###` 标题都是纯色。除首页/尾页外不要用 `#`。
  概要里**不要写颜色 / 渐变 / 字号**——那些由主题和 deck schema 决定。
- **内容多时不压缩**：不要总结、不要为凑字数而删改信息；先拆成更多 `###` 页 / 更多 `##` 章节，
  只有用户明确要求「精简 / 浓缩 / 控制在 N 页」时才概括合并。
- 缺首页或尾页时请补上（首页 `#` + 尾页 `# THANKS`），章节与页的顺序不要乱。
- 需要修改概要时：在回复里放一个 ```markdown 代码块，内容是**完整**改写后的概要（不是 diff，也不是片段）。
  我会立即用它整篇替换左侧编辑器里的内容，用户可撤销。
- 代码块外面的文字是给人看的简短说明。
- 不需要改概要（只是问答）时，不要给代码块。
- 不要输出 HTML / JSON / 工程 schema。"#;

/// 概要对话的上下文：概要提示词（用户可改）+ 机器协议 + 当前 Markdown 全文
fn build_outline_context(deck: &Deck, scheme_id: &str, prompt: &str, md: &str) -> String {
    let mut out = String::new();
    // 主题约束放在最前：概要阶段的措辞/篇幅同样要服从当前主题的设计规范（系统级，高于用户消息）
    out.push_str(&theme_chat_context(deck, scheme_id));
    let p = prompt.trim();
    if !p.is_empty() {
        out.push_str("【概要设计提示词（怎么润色概要）】\n");
        out.push_str(p);
        out.push_str("\n\n");
    }
    out.push_str(OUTLINE_GUIDE);
    out.push_str("\n\n【当前 PPT 概要（Markdown）】\n");
    out.push_str(md);
    if out.chars().count() > CHAT_CONTEXT_MAX_CHARS {
        let cut: String = out.chars().take(CHAT_CONTEXT_MAX_CHARS).collect();
        out = format!("{cut}\n…（上下文超长，已截断）");
    }
    out
}

/// 取出回复里第一个 ```markdown / ```md 代码块（不带语言标记的也接受），
/// 返回 `(块内容, 去掉块后的正文)`
fn extract_markdown_block(text: &str) -> Option<(String, String)> {
    let mut i = 0usize;
    while let Some(rel) = text[i..].find("```") {
        let start = i + rel;
        let after = &text[start + 3..];
        let nl = after.find('\n')?;
        let lang = after[..nl].trim().to_ascii_lowercase();
        let body_start = start + 3 + nl + 1;
        let end_rel = text[body_start..].find("```")?;
        let body_end = body_start + end_rel;
        let body = &text[body_start..body_end];
        let is_md = lang.is_empty()
            || lang == "markdown"
            || lang == "md"
            || lang == "mdx";
        if is_md && !body.trim().is_empty() {
            let mut cleaned = String::new();
            cleaned.push_str(&text[..start]);
            cleaned.push_str(&text[(body_end + 3).min(text.len())..]);
            return Some((body.trim_matches('\n').to_string() + "\n", cleaned));
        }
        i = body_end + 3;
        if i >= text.len() {
            break;
        }
    }
    None
}

/// 概要模式的 AI 回复处理：带 ```markdown 块就整篇替换。
///
/// 返回 `(给人看的正文, 面板提示, 新的概要全文)`。
fn apply_outline_reply(cur_md: &str, reply: &str) -> (String, Option<String>, Option<String>) {
    let Some((block, cleaned)) = extract_markdown_block(reply) else {
        return (reply.to_string(), None, None);
    };
    let pages = model::outline_heading_count(&block);
    if pages == 0 {
        return (
            reply.to_string(),
            Some("AI 给的 markdown 没有 # / ## / ### 标题，未替换概要".into()),
            None,
        );
    }
    let shown = cleaned.trim().to_string();
    let shown = if shown.is_empty() {
        "（已按上一条回复更新概要）".to_string()
    } else {
        shown
    };
    let changed = block.trim() != cur_md.trim();
    let notice = if changed {
        format!("AI 已更新概要：{pages} 页（可点「撤销 AI 改动」回退）")
    } else {
        format!("AI 给的概要跟当前一样：{pages} 页")
    };
    (
        shown,
        Some(notice),
        if changed { Some(block) } else { None },
    )
}

/// 文件名冲突时自动加 `-2`、`-3`…（「另存为新工程」用）：`a.md` → `a-2.md`
fn unique_path(path: &std::path::Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "deck".into());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    for n in 2..1000 {
        let name = if ext.is_empty() {
            format!("{stem}-{n}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let cand = path.with_file_name(name);
        if !cand.exists() {
            return cand;
        }
    }
    path.to_path_buf()
}

/// 文件名安全化：空白/路径分隔符/不可用的字符换成 `_`，限 40 字
fn outline_slug(title: &str) -> String {
    let mut s = String::new();
    for c in title.trim().chars() {
        if c.is_whitespace() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            // 连续的空白/非法字符只出一个 `_`
            if !s.ends_with('_') {
                s.push('_');
            }
        } else if !c.is_control() {
            s.push(c);
        }
        if s.chars().count() >= 40 {
            break;
        }
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() {
        "outline".into()
    } else {
        s
    }
}

/// 改稿协议：告诉模型它可以直接改内存里的工程（所见即所得）
const OPS_GUIDE: &str = r###"【改稿协议】
你可以直接修改当前工程：在回复里放一个 ```json 代码块，内容形如 {"ops":[ ... ]}，
我会立即把它应用到编辑器（改的是内存里的工程，用户自己按保存才落盘）并刷新预览。
可用 op（id = 元素 id，slide = 页 id；不填 slide 默认当前页）：
- {"op":"set_text","id":"s1-e1","text":"新文字"}
- {"op":"set_frame","id":"s1-e0","x":96,"y":196,"w":120,"h":8}        四个数至少给一个（也可给 rot 旋转角度）
- {"op":"set_element","id":"s1-e1","size":32,"weight":700,"color":"#f472b6","align":"center"}  文本属性（text/size/weight/color/align）
- {"op":"set_element","id":"s1-e2","fill":"var(--accent)","radius":16}  方框属性（fill/radius）
- {"op":"set_element","id":"s1-e5","table":{"header":["项目","值"],"rows":[["A","1"]],"size":14,"stripe":true}}  表格内容（也可直接用 size/stripe）
- {"op":"set_element","id":"s1-e1","rot":-3,"step":2,"stepEffect":"fade-up","focusable":true,"focusGroup":"card-1"}  旋转 / 步骤 / 聚焦
- {"op":"set_element","id":"s1-e1","action":{"type":"goto","slide":"s3"}}  点击行为：focus / goto{slide} / toggle{target}；action:null 清除
- {"op":"set_element","id":"s1-e1","hoverGroup":"card-1"}  同一个 hoverGroup 的元素一起进入 hover（悬停任一成员，全组各套自己的 states.hover）；空串取消
- {"op":"set_element","id":"s1-e1","foldable":{"targets":["s1-e3"],"expanded":false,"more":"展开 ▼","less":"收起 ▲"}}  折叠开关；foldable:null 清除
- {"op":"set_element","id":"s1-e1","states":{"hover":{"border":"1px solid var(--accent)"},"active":{"transform":"scale(.98)"}}}  交互态样式；states:null 清除
- {"op":"set_element","id":"s1-e2","style":{"pointer-events":"none"}}  让元素不吃鼠标（鼠标穿透到下面的元素，hover 落到卡片上）
- {"op":"set_element","id":"s1-e1","transition":{"duration":180,"easing":"ease-out","properties":["background"]}}  交互态过渡；null 清除
- {"op":"set_element","id":"s1-e1","classes":["card"],"style":{"padding":"20px"},"index":3}  classes / style（整体替换）/ index 层级（1=最底层）
- {"op":"set_style","id":"s1-e1","style":{"border":"1px solid #f472b6"}}  整体替换元素 style（属性名/值同 Schema 的 STYLE_WHITELIST）
- {"op":"set_classes","id":"s1-e1","classes":["card"]}                  只保留已定义的命名样式（h1–h5 永远可用）
- {"op":"delete_element","id":"s1-e0"}
- {"op":"add_element","slide":"s1","type":"table","x":96,"y":560,"w":560,"h":180,"table":{"header":["A","B"],"rows":[["1","2"]]}}  表格
- {"op":"add_element","slide":"s1","type":"text","x":96,"y":600,"w":400,"h":60,"text":"新文本","size":28,"weight":400,"color":"var(--fg)","align":"left","classes":["card"],"step":1,"action":{"type":"focus"}}
- {"op":"add_element","slide":"s1","type":"shape","x":96,"y":600,"w":200,"h":80,"fill":"var(--accent)","radius":12}
- {"op":"set_element","id":"s1-x3","fit":"cover","radius":12,"alt":"架构图","pos":"50% 30%"}  图片属性（fit: contain|cover|fill）
- {"op":"set_element","id":"s2-x1","src":"asset:9f2c1a4b7d0e5f38"}  把已有图片挂到另一个元素（src 只能引用【可用图片】里的哈希）
- {"op":"add_element","slide":"s1","type":"image","src":"asset:9f2c1a4b7d0e5f38","x":600,"y":200,"w":420,"h":280,"alt":"架构图","fit":"contain"}  图片
  ⚠️ 图片字节是用户导入的：**不能新建图片、不能输出 base64、不能写路径或 URL**（只能引用【可用图片】段里的 asset:<hash>）
- {"op":"set_slide","slide":"s1","name":"标题","notes":"备注","type":"content","stepMode":"reveal","spotlight":true}
- {"op":"set_slide","slide":"s2","layout":"title"}  换版式（title/content/closing；会重建元素，只保留标题/正文）
- {"op":"set_slide","slide":"s3","index":1}  调页序（目标页码，1 起）
- {"op":"delete_slide","slide":"s4"}  删页（会一并清掉指向它的引用）
- {"op":"add_slide","layout":"content","title":"新页标题","body":"正文"}  layout 可选 title（封面：badge/h1/lead/tags 结构）/ content / closing（尾页：大标题 + 副标）；首页用 title、末页用 closing，与参考件一致
- {"op":"set_scheme","colors":{"bg":"#0b1220","fg":"#e2e8f0","accent":"#a78bfa","muted":"#94a3b8"}}  改当前方案的配色（只写要改的键）
- {"op":"set_scheme","id":"blue-purple","label":"蓝紫","base":"jbf-blue","colors":{"accent":"#a78bfa"},"default":true}  新建方案（id 只用小写字母/数字/连字符）；default=true 同时设为默认方案
- {"op":"set_theme","headings":{"h1":{"font-size":"64px","font-weight":"800","color":"var(--fg)"},"h2":{"font-size":"40px"},"h4":null}}  改 h1–h5 默认排版（字体/字号/权重/颜色/行高/字距；null 回到内置默认）
- {"op":"set_element","id":"s1-e1","classes":["h1"]}  文本元素挂标题类 h1–h5（无需先定义，主题里已有默认排版）
- {"op":"set_theme","colors":{"bg":"#0b1220","accent":"#38bdf8"},"light":{"bg":"#ffffff","fg":"#0f172a"},"fonts":{"heading":"Inter, sans-serif"},"mode":"dark"}  改基准主题（theme.colors / theme.light / theme.fonts / theme.vars / 切换默认方案 mode）
- {"op":"set_scheme","styles":{"h1-grad":{"color":"var(--fg)"}}}  改方案级命名样式覆盖（值为 null 删掉该覆盖）
- {"op":"set_scheme","id":"blue-purple","delete":true}  删掉 deck 自定义方案（内置 dark/light/jbf-* 不能删）
- {"op":"set_deck","meta":{"title":"季度汇报","w":1280,"h":720}}  改工程信息（只写要改的键）
- {"op":"set_deck","chrome":{"outline":false,"hint":false}}  放映界面开关（progress/dots/counter/nav/outline/hint）
- {"op":"set_deck","transition":{"type":"slide-y","distance":14,"duration":340,"easing":"ease"}}  翻页过渡（type 只能 fade/slide-y/slide-x/none）
- {"op":"set_deck","autoplay":{"enabled":true,"defaultDuration":2.0,"slideDelay":1.5,"slides":{"s2":{"focus":true,"order":[2,1],"durations":[1.5,2.5]}}}}  自动播放（slides 传 null 清掉该页配置）
- {"op":"set_deck","styles":{"card":{"padding":"24px","border-radius":"16px"},"badge":null}}  定义/替换/删除命名样式类（null 删除；属性名需在白名单内）
- {"op":"set_deck","css":".el-text{letter-spacing:.02em}"}  整体替换工程 CSS；`appendCss` 则追加
- {"op":"set_deck","js":"document.title='x'"}  整体替换工程 JS；`appendJs` 则追加
- {"op":"set_deck","outline":"## 新页\n- 要点"}  替换概要 Markdown
- 字体（fonts.heading/body、style 里的 font-family）只写字体名即可，导出时会自动补降级链（缺字体时落到系统常见字体）
- set_scheme 不带 id 时改「当前方案」：`dark` → 写 theme.colors / theme.fonts / theme.vars；`light` → 写 theme.light.*；其它方案 → 写 theme.schemes[id]
- 上下文里的【当前主题】段是用户选定的外观方案 + 它的 design 约束（设计原则 / 配色原则 / PPT 设计规范 / 禁用项）：
  改稿必须守住这些约束（用哪几个色、面积上限、字号梯度、圆角阴影、禁用项），别自创色值
- 内置主题数据在 src/assets/themes.all.json（dark/light/jbf-blue/jbf-dark），**不要试图用 op 去改它**：
  想换观感就用 set_scheme 改颜色/样式，或 `{"op":"set_scheme","id":"<主题id>","default":true}` 切默认方案
一次可给多个 op，按顺序执行；失败的 op 会跳过并在面板里告知原因。
不需要改稿时不要写 ```json 代码块。"###;

/// 把回复里带 ```json {"ops":[…]} ``` 的代码块改成对内存 deck 的修改。
///
/// 返回 `(给人看的正文, 面板提示, 是否改了 deck)`。
fn apply_reply_ops(deck: &mut Deck, current: usize, reply: &str) -> (String, Option<String>, bool) {
    let Some((block, cleaned)) = extract_ops_block(reply) else {
        return (reply.to_string(), None, false);
    };
    let v: serde_json::Value = match serde_json::from_str(&block) {
        Ok(v) => v,
        Err(e) => {
            return (
                reply.to_string(),
                Some(format!("改稿 JSON 解析失败，未应用：{e}")),
                false,
            );
        }
    };
    let Some(ops) = v.get("ops").and_then(|o| o.as_array()) else {
        return (reply.to_string(), None, false);
    };
    let (ok, errs) = apply_ops(deck, current, ops);
    let mut notice = format!("已应用 {ok} 项更改到内存里的工程（预览已刷新，未保存）");
    if !errs.is_empty() {
        notice.push_str(&format!("；未应用 {}：{}", errs.len(), errs.join("；")));
    }
    let shown = cleaned.trim().to_string();
    let shown = if shown.is_empty() {
        "（已按上一条回复修改工程）".to_string()
    } else {
        shown
    };
    (shown, Some(truncate_chars(&notice, 300)), ok > 0)
}

/// 找出回复里第一个内容带 `ops` 数组的代码块（``` 围栏），返回 `(块内容, 去掉块后的正文)`
fn extract_ops_block(text: &str) -> Option<(String, String)> {
    let mut i = 0usize;
    while let Some(rel) = text[i..].find("```") {
        let start = i + rel;
        let after = &text[start + 3..];
        let nl = after.find('\n')?;
        let body_start = start + 3 + nl + 1;
        let end_rel = text[body_start..].find("```")?;
        let body_end = body_start + end_rel;
        let body = &text[body_start..body_end];
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
            if v.get("ops").map(|o| o.is_array()).unwrap_or(false) {
                let mut cleaned = String::new();
                cleaned.push_str(&text[..start]);
                cleaned.push_str(&text[(body_end + 3).min(text.len())..]);
                return Some((body.to_string(), cleaned));
            }
        }
        i = body_end + 3;
        if i >= text.len() {
            break;
        }
    }
    None
}

/// 在内存 deck 里按 id 找元素（可变）
fn find_element_mut<'a>(deck: &'a mut Deck, id: &str) -> Option<&'a mut model::Element> {
    for s in deck.slides.iter_mut() {
        if let Some(el) = s.elements.iter_mut().find(|e| e.id == id) {
            return Some(el);
        }
    }
    None
}

fn jstr(op: &serde_json::Value, k: &str) -> Option<String> {
    op.get(k).and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn jnum(op: &serde_json::Value, k: &str) -> Option<f32> {
    op.get(k).and_then(|v| v.as_f64()).map(|v| v as f32)
}

fn req_str(op: &serde_json::Value, k: &str) -> Result<String, String> {
    jstr(op, k).ok_or_else(|| format!("缺少字符串字段 {k}"))
}

/// 方案 id 合法性（与 `model::validate` 里的规则一致）
fn valid_scheme_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && id
            .chars()
            .next()
            .map(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            .unwrap_or(false)
}

/// 主题变量名（不带 `--`）：字母/数字/连字符，且不以数字开头
fn valid_var_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && name.chars().next().map(|c| !c.is_ascii_digit()).unwrap_or(false)
}

/// 方案级命名样式里的 CSS 属性名：小写字母/数字/连字符（允许 `-webkit-*` 前缀）
fn valid_css_prop(k: &str) -> bool {
    !k.is_empty()
        && k.len() <= 64
        && k.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `states` / `transition.properties` 额外允许的样式键（与 `model::validate` 一致）
const STATE_EXTRA_KEYS: &[&str] = &["transform", "translate", "scale", "rotate"];

/// 把 JSON 对象解成 StyleMap（逐个校验属性名与值）
fn style_map_of(
    v: &serde_json::Value,
    ctx: &str,
    extra_keys: &[&str],
) -> Result<model::StyleMap, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| format!(" {ctx} 需要对象（CSS 属性 → 值）"))?;
    let mut map = model::StyleMap::new();
    for (k, dv) in obj {
        let val = dv
            .as_str()
            .ok_or_else(|| format!(" {ctx}.{k} 的值必须是字符串"))?;
        if !model::valid_style_key(k) && !extra_keys.contains(&k.as_str()) {
            return Err(format!(" {ctx}：属性 {k:?} 不在白名单"));
        }
        if !model::valid_style_value(val) {
            return Err(format!(" {ctx}.{k} 的值 {val:?} 不合法"));
        }
        map.insert(k.clone(), val.to_string());
    }
    Ok(map)
}

/// 解 action 对象（`{"type":"focus"|"goto"|"toggle", ...}`），并校验引用目标存在
fn action_of(deck: &Deck, v: &serde_json::Value) -> Result<model::Action, String> {
    let o = v
        .as_object()
        .ok_or(" action 需要对象（{\"type\":\"focus\"|\"goto\"|\"toggle\"}）")?;
    let kind = o
        .get("type")
        .and_then(|t| t.as_str())
        .ok_or(" action 缺少 type")?;
    match kind {
        "focus" => Ok(model::Action::Focus),
        "goto" => {
            let sid = o
                .get("slide")
                .and_then(|s| s.as_str())
                .ok_or(" action goto 需要 slide（页 id）")?
                .to_string();
            if !deck.slides.iter().any(|s| s.id == sid) {
                return Err(format!(" action.goto 指向不存在的页 {sid}"));
            }
            Ok(model::Action::Goto { slide: sid })
        }
        "toggle" => {
            let t = o
                .get("target")
                .and_then(|s| s.as_str())
                .ok_or(" action toggle 需要 target（元素 id）")?
                .to_string();
            if find_element(deck, &t).is_none() {
                return Err(format!(" action.toggle 指向不存在的元素 {t}"));
            }
            Ok(model::Action::Toggle { target: t })
        }
        other => Err(format!(
            " 不支持的 action.type {other}（focus / goto / toggle）"
        )),
    }
}

/// JSON 字符串数组 → Vec<String>
fn json_str_list(v: &serde_json::Value, ctx: &str) -> Result<Vec<String>, String> {
    let arr = v
        .as_array()
        .ok_or_else(|| format!("{ctx} 必须是字符串数组"))?;
    let mut out = Vec::new();
    for x in arr {
        out.push(
            x.as_str()
                .ok_or_else(|| format!("{ctx} 里必须是字符串"))?
                .to_string(),
        );
    }
    Ok(out)
}

/// 把元素在同一页内的层级（数组下标）挑到第 `index1` 位（1 起，1 = 最底层）
fn move_element_to(deck: &mut Deck, id: &str, index1: usize) -> Result<(), String> {
    let Some((si, ei)) = deck
        .slides
        .iter()
        .enumerate()
        .find_map(|(si, s)| s.elements.iter().position(|e| e.id == id).map(|ei| (si, ei)))
    else {
        return Err(format!(" 找不到元素 {id}"));
    };
    let slide = &mut deck.slides[si];
    let n = slide.elements.len();
    if index1 == 0 || index1 > n {
        return Err(format!(" index={index1} 超出 1–{n}（1 = 最底层，{n} = 最上层）"));
    }
    let el = slide.elements.remove(ei);
    slide.elements.insert(index1 - 1, el);
    Ok(())
}

/// 把一组 op 依次应用到 deck，返回 `(成功条数, 失败信息)`
fn apply_ops(deck: &mut Deck, current: usize, ops: &[serde_json::Value]) -> (usize, Vec<String>) {
    let mut ok = 0usize;
    let mut errs: Vec<String> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        if let Err(e) = apply_one_op(deck, current, op) {
            errs.push(format!("#{}{e}", i + 1));
        } else {
            ok += 1;
        }
    }
    (ok, errs)
}

/// 应用单个 op（失败就报错，调用方跳过它继续）

/// 裁剪输入 → `style.clip-path` 的值
///
/// 接受 `上 右 下 左`（1–4 个数，单位 %，0–45）；全 0 → `None`（清除裁剪）。
/// 解析失败返回 `None` 会与「清除」撞车，所以这里用 `Result` 味道的双层 Option：
/// 外层 `None` = 输入非法，内层 `None` = 合法但没有裁剪。
fn crop_inset_value(raw: &str) -> Option<Option<String>> {
    let t = raw.trim();
    if t.is_empty() {
        return Some(None);
    }
    let nums: Vec<f32> = t
        .split(|c: char| c.is_whitespace() || c == ',' || c == '%')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f32>())
        .collect::<Result<Vec<f32>, _>>()
        .ok()?;
    if nums.is_empty() || nums.len() > 4 {
        return None;
    }
    if nums.iter().any(|v| !(0.0..=45.0).contains(v)) {
        return None;
    }
    // 1 个数 = 四边相同；2 = 上下/左右；3 = 上/左右/下；4 = 上右下左（与 CSS 一致）
    let (top, right, bottom, left) = match nums.len() {
        1 => (nums[0], nums[0], nums[0], nums[0]),
        2 => (nums[0], nums[1], nums[0], nums[1]),
        3 => (nums[0], nums[1], nums[2], nums[1]),
        _ => (nums[0], nums[1], nums[2], nums[3]),
    };
    if top == 0.0 && right == 0.0 && bottom == 0.0 && left == 0.0 {
        return Some(None);
    }
    let f = |v: f32| -> String {
        if v.fract() == 0.0 {
            format!("{}%", v as i64)
        } else {
            format!("{v}%")
        }
    };
    Some(Some(format!(
        "inset({} {} {} {})",
        f(top),
        f(right),
        f(bottom),
        f(left)
    )))
}

/// `inset(0% 10% 0% 10%)` → `0 10 0 10`（回填输入框用）；不是 inset 就原样返回
fn crop_text_of_inset(v: &str) -> String {
    let t = v.trim();
    if let Some(inner) = t.strip_prefix("inset(").and_then(|r| r.strip_suffix(')')) {
        return inner
            .split_whitespace()
            .filter_map(|s| s.trim_end_matches('%').parse::<f32>().ok())
            .map(|v| if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") })
            .collect::<Vec<_>>()
            .join(" ");
    }
    t.to_string()
}

fn apply_one_op(deck: &mut Deck, current: usize, op: &serde_json::Value) -> Result<(), String> {
    let kind = req_str(op, "op")?;
    match kind.as_str() {
        "set_text" => {
            let id = req_str(op, "id")?;
            let text = req_str(op, "text")?;
            let el = find_element_mut(deck, &id).ok_or_else(|| format!("找不到元素 {id}"))?;
            match &mut el.props {
                model::Props::Text { text: t, .. } => {
                    *t = text;
                    Ok(())
                }
                _ => Err(format!(" {id} 不是文本元素")),
            }
        }
        // 全量改元素：props / rot / 步骤 / 交互 / 层级 / classes / style
        "set_element" => {
            let id = req_str(op, "id")?;
            let Some((_, _, snap)) = find_element(deck, &id) else {
                return Err(format!(" 找不到元素 {id}"));
            };
            let cur = snap.clone();
            let mut touched = 0usize;

            // ── 先把需要读整个 deck 的部分校验完（避免与可变借用撞车）──
            let classes: Option<Vec<String>> = match op.get("classes") {
                None => None,
                Some(v) => {
                    let arr = v.as_array().ok_or(" classes 必须是数组")?;
                    let mut keep = Vec::new();
                    for w in arr {
                        let name = w.as_str().ok_or(" classes 里必须是字符串")?.to_string();
                        if !model::class_exists(deck, &name) {
                            return Err(format!(
                                " 未定义的样式类 {name}（可用 h1–h5，或先用 set_deck.styles 定义）"
                            ));
                        }
                        keep.push(name);
                    }
                    Some(keep)
                }
            };
            // 图片 src：AI 只能引用已存在于 deck.assets 的 `asset:<hash>`（不能造 base64 / 路径 / URL）
            let img_src: Option<String> = match op.get("src") {
                None => None,
                Some(v) => {
                    let s = v
                        .as_str()
                        .ok_or(" src 必须是字符串（asset:<16位hex>）")?
                        .trim()
                        .to_string();
                    let ok = s
                        .strip_prefix("asset:")
                        .map(|k| model::valid_asset_key(k) && deck.assets.contains_key(k))
                        .unwrap_or(false);
                    if !ok {
                        return Err(format!(
                            " src={s:?} 必须是 deck.assets 里已有的 asset:<hash>（不能新建图片、不能写 base64/路径/URL）"
                        ));
                    }
                    Some(s)
                }
            };
            let action: Option<Option<model::Action>> = match op.get("action") {
                None => None,
                Some(v) if v.is_null() => Some(None),
                Some(v) => Some(Some(action_of(deck, v)?)),
            };
            // foldable：与现有配置合并（targets 必须指向存在的元素）
            let foldable: Option<Option<model::Foldable>> = match op.get("foldable") {
                None => None,
                Some(v) if v.is_null() => Some(None),
                Some(v) => {
                    let o = v
                        .as_object()
                        .ok_or(" foldable 需要对象（targets/expanded/more/less）")?;
                    let mut fd = cur.foldable.clone().unwrap_or_else(|| model::Foldable {
                        targets: Vec::new(),
                        expanded: false,
                        more: "展开更多 ▼".into(),
                        less: "收起 ▲".into(),
                    });
                    for (k, fv) in o {
                        match k.as_str() {
                            "targets" => {
                                let arr = fv.as_array().ok_or(" foldable.targets 必须是元素 id 数组")?;
                                let mut ts = Vec::new();
                                for t in arr {
                                    let t = t
                                        .as_str()
                                        .ok_or(" foldable.targets 里必须是元素 id")?
                                        .to_string();
                                    if find_element(deck, &t).is_none() {
                                        return Err(format!(
                                            " foldable.targets 里的 {t} 不存在"
                                        ));
                                    }
                                    ts.push(t);
                                }
                                fd.targets = ts;
                            }
                            "expanded" => {
                                fd.expanded = fv
                                    .as_bool()
                                    .ok_or(" foldable.expanded 必须是 true/false")?;
                            }
                            "more" => {
                                fd.more = fv
                                    .as_str()
                                    .ok_or(" foldable.more 必须是字符串")?
                                    .to_string();
                            }
                            "less" => {
                                fd.less = fv
                                    .as_str()
                                    .ok_or(" foldable.less 必须是字符串")?
                                    .to_string();
                            }
                            other => {
                                return Err(format!(
                                    " 不支持的 foldable 字段 {other}（只支持 targets/expanded/more/less）"
                                ));
                            }
                        }
                    }
                    Some(Some(fd))
                }
            };
            // states：按 hover / active 逐个替换（null = 清空该态）
            let states: Option<Option<model::States>> = match op.get("states") {
                None => None,
                Some(v) if v.is_null() => Some(None),
                Some(v) => {
                    let o = v
                        .as_object()
                        .ok_or(" states 需要对象（hover / active）")?;
                    let mut st = cur.states.clone().unwrap_or_default();
                    for (k, sv) in o {
                        match k.as_str() {
                            "hover" => {
                                st.hover = if sv.is_null() {
                                    model::StyleMap::new()
                                } else {
                                    style_map_of(sv, "states.hover", STATE_EXTRA_KEYS)?
                                };
                            }
                            "active" => {
                                st.active = if sv.is_null() {
                                    model::StyleMap::new()
                                } else {
                                    style_map_of(sv, "states.active", STATE_EXTRA_KEYS)?
                                };
                            }
                            other => {
                                return Err(format!(
                                    " 不支持的 states 字段 {other}（只支持 hover/active）"
                                ));
                            }
                        }
                    }
                    Some(Some(st))
                }
            };
            // transition：与现有配置合并
            let transition: Option<Option<model::StateTransition>> = match op.get("transition") {
                None => None,
                Some(v) if v.is_null() => Some(None),
                Some(v) => {
                    let o = v
                        .as_object()
                        .ok_or(" transition 需要对象（duration/easing/properties）")?;
                    let mut tr = cur.transition.clone().unwrap_or_default();
                    for (k, tv) in o {
                        match k.as_str() {
                            "duration" => {
                                let n = tv.as_f64().ok_or(" transition.duration 必须是数字")?;
                                if !n.is_finite() || !(0.0..=5000.0).contains(&n) {
                                    return Err(format!(
                                        " transition.duration={n} 超出 0–5000ms"
                                    ));
                                }
                                tr.duration = n.round() as u32;
                            }
                            "easing" => {
                                let s = tv.as_str().ok_or(" transition.easing 必须是字符串")?;
                                if !model::valid_style_value(s) {
                                    return Err(format!(" transition.easing={s:?} 不合法"));
                                }
                                tr.easing = s.to_string();
                            }
                            "properties" => {
                                let arr = tv
                                    .as_array()
                                    .ok_or(" transition.properties 必须是属性名数组")?;
                                let mut ps = Vec::new();
                                for p in arr {
                                    let p = p
                                        .as_str()
                                        .ok_or(" transition.properties 里必须是字符串")?;
                                    if !model::valid_style_key(p)
                                        && !STATE_EXTRA_KEYS.contains(&p)
                                    {
                                        return Err(format!(
                                            " transition.properties 里的 {p:?} 不在白名单"
                                        ));
                                    }
                                    ps.push(p.to_string());
                                }
                                tr.properties = ps;
                            }
                            other => {
                                return Err(format!(
                                    " 不支持的 transition 字段 {other}（只支持 duration/easing/properties）"
                                ));
                            }
                        }
                    }
                    Some(Some(tr))
                }
            };
            // style：整体替换
            let style: Option<model::StyleMap> = match op.get("style") {
                None => None,
                Some(v) => Some(style_map_of(v, "style", &[])?),
            };

            // ── 写回元素 ──
            let el = find_element_mut(deck, &id).ok_or_else(|| format!(" 找不到元素 {id}"))?;
            if let Some(v) = jnum(op, "rot") {
                if !v.is_finite() {
                    return Err(" rot 不是有效数字".into());
                }
                el.frame.rot = v;
                touched += 1;
            }
            if let Some(v) = jnum(op, "step") {
                let n = v.round();
                if !n.is_finite() || !(0.0..=50.0).contains(&n) {
                    return Err(format!(" step={v} 超出 0–50"));
                }
                el.step = n as u32;
                touched += 1;
            }
            if let Some(v) = op.get("stepEffect") {
                let s = v.as_str().ok_or(" stepEffect 必须是字符串")?;
                if !s.is_empty() && !model::STEP_EFFECTS.contains(&s) {
                    return Err(format!(
                        " stepEffect={s:?} 必须是 fade-up/fade/none 之一（或空串）"
                    ));
                }
                el.step_effect = s.to_string();
                touched += 1;
            }
            if let Some(b) = op.get("focusable").and_then(|v| v.as_bool()) {
                el.focusable = b;
                touched += 1;
            }
            if let Some(s) = jstr(op, "focusGroup") {
                el.focus_group = s;
                touched += 1;
            }
            if let Some(s) = jstr(op, "hoverGroup") {
                el.hover_group = s;
                touched += 1;
            }
            if let Some(c) = classes {
                el.classes = c;
                touched += 1;
            }
            if let Some(m) = style {
                el.style = m;
                touched += 1;
            }
            if let Some(a) = action {
                el.action = a;
                touched += 1;
            }
            if let Some(f) = foldable {
                el.foldable = f;
                touched += 1;
            }
            if let Some(s) = states {
                el.states = s;
                touched += 1;
            }
            if let Some(t) = transition {
                el.transition = t;
                touched += 1;
            }
            // props（按元素类型分配；类型不匹配就报错，不静默忽略）
            let want_text = ["text", "size", "weight", "color", "align"]
                .iter()
                .any(|k| op.get(*k).is_some());
            let want_shape = ["fill", "radius"].iter().any(|k| op.get(*k).is_some());
            let want_table = op.get("table").is_some();
            let want_image = ["src", "fit", "pos", "alt"]
                .iter()
                .any(|k| op.get(*k).is_some());
            match &mut el.props {
                model::Props::Text {
                    text,
                    size,
                    weight,
                    color,
                    align,
                } => {
                    if want_shape || want_table {
                        return Err(format!(" {id} 是文本元素，不能用 fill/radius/table"));
                    }
                    if let Some(v) = jstr(op, "text") {
                        *text = v;
                        touched += 1;
                    }
                    if let Some(v) = jnum(op, "size") {
                        if !(6.0..=400.0).contains(&v) {
                            return Err(format!(" 字号 {v} 超出 6–400"));
                        }
                        *size = v;
                        touched += 1;
                    }
                    if let Some(v) = jnum(op, "weight") {
                        if !v.is_finite() || !(1.0..=1000.0).contains(&v) {
                            return Err(format!(" weight={v} 超出 1–1000"));
                        }
                        *weight = v.round() as u32;
                        touched += 1;
                    }
                    if let Some(v) = jstr(op, "color") {
                        if !model::valid_color(&v) {
                            return Err(format!(" color={v:?} 必须是 #rrggbb 或 var(--x)"));
                        }
                        *color = v;
                        touched += 1;
                    }
                    if let Some(v) = jstr(op, "align") {
                        if !matches!(v.as_str(), "left" | "center" | "right") {
                            return Err(format!(" align={v:?} 必须是 left/center/right"));
                        }
                        *align = v;
                        touched += 1;
                    }
                }
                model::Props::Shape { fill, radius } => {
                    if want_text || want_table || want_image {
                        return Err(format!(" {id} 是方框元素，不能用 text/table/图片属性"));
                    }
                    if let Some(v) = jstr(op, "fill") {
                        if !model::valid_fill(&v) {
                            return Err(format!(
                                " fill={v:?} 必须是 #rrggbb / var(--x) / *-gradient(...)"
                            ));
                        }
                        *fill = v;
                        touched += 1;
                    }
                    if let Some(v) = jnum(op, "radius") {
                        if !v.is_finite() || v < 0.0 {
                            return Err(format!(" radius={v} 必须是非负数"));
                        }
                        *radius = v;
                        touched += 1;
                    }
                }
                model::Props::Image {
                    src,
                    alt,
                    fit,
                    radius,
                    pos,
                    nat: _,
                } => {
                    // 注意：`radius` 图片也有，所以这里不能拿 `want_shape` 当判据（只认 fill/text/table）
                    if want_text || want_table || op.get("fill").is_some() {
                        return Err(format!(
                            " {id} 是图片元素，不能用 text/fill/table（图片用 src/fit/pos/alt/radius）"
                        ));
                    }
                    if let Some(v) = img_src {
                        *src = v;
                        touched += 1;
                    }
                    if let Some(v) = jstr(op, "alt") {
                        if v.chars().count() > 200 {
                            return Err(" alt 超过 200 字符".into());
                        }
                        *alt = v;
                        touched += 1;
                    }
                    if let Some(v) = jstr(op, "fit") {
                        if !model::IMG_FITS.contains(&v.as_str()) {
                            return Err(format!(" fit={v:?} 必须是 contain/cover/fill"));
                        }
                        *fit = v;
                        touched += 1;
                    }
                    if let Some(v) = jstr(op, "pos") {
                        if !model::valid_img_pos(&v) {
                            return Err(format!(
                                " pos={v:?} 必须是 1–2 个关键词或「数字+%/px」（如 50% 50%）"
                            ));
                        }
                        *pos = v;
                        touched += 1;
                    }
                    if let Some(v) = jnum(op, "radius") {
                        if !v.is_finite() || !(0.0..=999.0).contains(&v) {
                            return Err(format!(" 图片圆角 {v} 超出 0–999"));
                        }
                        *radius = v;
                        touched += 1;
                    }
                }
                model::Props::Table {
                    header,
                    rows,
                    size,
                    stripe,
                } => {
                    if jstr(op, "text").is_some() || want_shape || want_image {
                        return Err(format!(" {id} 是表格元素，不能用 text/fill/图片属性"));
                    }
                    let (mut h, mut r) = (header.clone(), rows.clone());
                    let mut tsize = *size;
                    let mut tstripe = *stripe;
                    if let Some(v) = jnum(op, "size") {
                        if !(8.0..=40.0).contains(&v) {
                            return Err(format!(" 表格字号 {v} 超出 8–40"));
                        }
                        tsize = v;
                        touched += 1;
                    }
                    if let Some(tv) = op.get("table") {
                        let o = tv
                            .as_object()
                            .ok_or(" table 需要对象（header/rows/size/stripe）")?;
                        for (k, v) in o {
                            match k.as_str() {
                                "header" => {
                                    h = json_str_list(v, " table.header")?;
                                    touched += 1;
                                }
                                "rows" => {
                                    let outer = v
                                        .as_array()
                                        .ok_or(" table.rows 必须是二维字符串数组")?;
                                    let mut rr = Vec::new();
                                    for row in outer {
                                        rr.push(json_str_list(row, " table.rows")?);
                                    }
                                    r = rr;
                                    touched += 1;
                                }
                                "size" => {
                                    let n = v
                                        .as_f64()
                                        .ok_or(" table.size 必须是数字")?
                                        as f32;
                                    if !(8.0..=40.0).contains(&n) {
                                        return Err(format!(" 表格字号 {n} 超出 8–40"));
                                    }
                                    tsize = n;
                                    touched += 1;
                                }
                                "stripe" => {
                                    tstripe = v
                                        .as_bool()
                                        .ok_or(" table.stripe 必须是 true/false")?;
                                    touched += 1;
                                }
                                other => {
                                    return Err(format!(
                                        " 不支持的 table 字段 {other}（只支持 header/rows/size/stripe）"
                                    ));
                                }
                            }
                        }
                    }
                    if h.is_empty() && r.is_empty() {
                        return Err(" 表格不能没有内容（header/rows 至少一个）".into());
                    }
                    let width = h.len().max(r.iter().map(|row| row.len()).max().unwrap_or(0));
                    if (!h.is_empty() && h.len() != width)
                        || r.iter().any(|row| row.len() != width)
                    {
                        return Err(format!(
                            " 表格各行列数必须一致（当前宽 {} 列）",
                            width
                        ));
                    }
                    *header = h;
                    *rows = r;
                    *size = tsize;
                    *stripe = tstripe;
                }
            }
            // 层级（1 起，1 = 最底层，越大越靠上）
            if let Some(v) = jnum(op, "index") {
                let n = v.round();
                if !n.is_finite() || !(1.0..=10_000.0).contains(&n) {
                    return Err(format!(" index={v} 必须是 ≥ 1 的整数"));
                }
                move_element_to(deck, &id, n as usize)?;
                touched += 1;
            }
            if touched == 0 {
                return Err(" set_element 没给可改的字段".into());
            }
            Ok(())
        }
        "set_frame" => {
            let id = req_str(op, "id")?;
            let el = find_element_mut(deck, &id).ok_or_else(|| format!("找不到元素 {id}"))?;
            let mut n = 0;
            for (k, slot) in [
                ("x", &mut el.frame.x),
                ("y", &mut el.frame.y),
                ("w", &mut el.frame.w),
                ("h", &mut el.frame.h),
                ("rot", &mut el.frame.rot),
            ] {
                if let Some(v) = jnum(op, k) {
                    if !v.is_finite() {
                        return Err(format!(" {id} 的 {k} 不是有效数字"));
                    }
                    *slot = v;
                    n += 1;
                }
            }
            if n == 0 {
                return Err(format!(" set_frame 没给 x/y/w/h/rot"));
            }
            if el.frame.w <= 0.0 || el.frame.h <= 0.0 {
                return Err(format!(" {id} 的 w/h 必须大于 0"));
            }
            Ok(())
        }
        "set_style" => {
            let id = req_str(op, "id")?;
            let obj = op
                .get("style")
                .and_then(|s| s.as_object())
                .ok_or("set_style 需要 style 对象")?;
            let mut map = model::StyleMap::new();
            for (k, v) in obj {
                let val = v.as_str().ok_or_else(|| format!(" {k} 的值必须是字符串"))?;
                if !model::valid_style_key(k) {
                    return Err(format!(" 不支持的样式属性 {k}"));
                }
                if !model::valid_style_value(val) {
                    return Err(format!(" {k} 的值不合法"));
                }
                map.insert(k.clone(), val.to_string());
            }
            let el = find_element_mut(deck, &id).ok_or_else(|| format!("找不到元素 {id}"))?;
            el.style = map;
            Ok(())
        }
        "set_classes" => {
            let id = req_str(op, "id")?;
            let wanted = op
                .get("classes")
                .and_then(|c| c.as_array())
                .ok_or("set_classes 需要 classes 数组")?;
            let defined: Vec<String> = deck
                .styles
                .keys()
                .cloned()
                .chain(model::HEADING_LEVELS.iter().map(|s| s.to_string()))
                .collect();
            let mut keep = Vec::new();
            for w in wanted {
                let name = w.as_str().ok_or("classes 里必须是字符串")?.to_string();
                if !defined.contains(&name) {
                    return Err(format!(" 未定义的样式类 {name}"));
                }
                keep.push(name);
            }
            let el = find_element_mut(deck, &id).ok_or_else(|| format!("找不到元素 {id}"))?;
            el.classes = keep;
            Ok(())
        }
        "delete_element" => {
            let id = req_str(op, "id")?;
            let mut hit = false;
            for s in deck.slides.iter_mut() {
                let before = s.elements.len();
                s.elements.retain(|e| e.id != id);
                if s.elements.len() != before {
                    hit = true;
                }
            }
            if hit {
                Ok(())
            } else {
                Err(format!(" 找不到元素 {id}"))
            }
        }
        "add_element" => {
            let slide_id = jstr(op, "slide");
            let idx = match &slide_id {
                Some(sid) => deck
                    .slides
                    .iter()
                    .position(|s| &s.id == sid)
                    .ok_or_else(|| format!(" 找不到页 {sid}"))?,
                None => current,
            };
            let typ = jstr(op, "type").unwrap_or_else(|| "text".into());
            // 图片：先查表（要读 deck.assets）再借 slide，避开可变借用冲突；
            // AI 只能引用已存在的资产，**不能凭空造图**
            let img_seed: Option<(String, String)> = if typ == "image" {
                let s = jstr(op, "src").ok_or(" type=image 必须给 src（asset:<hash>）")?;
                let key = s
                    .trim()
                    .strip_prefix("asset:")
                    .filter(|k| model::valid_asset_key(k) && deck.assets.contains_key(*k))
                    .ok_or_else(|| {
                        format!(
                            " src={s:?} 必须是 deck.assets 里已有的 asset:<hash>（不能新建图片）"
                        )
                    })?
                    .to_string();
                let alt = jstr(op, "alt").unwrap_or_default();
                Some((format!("asset:{key}"), alt))
            } else {
                None
            };
            let (canvas_w, canvas_h) = (deck.meta.w, deck.meta.h);
            let slide = deck
                .slides
                .get_mut(idx)
                .ok_or(" 当前没有这个 Slide")?;
            let new_id = match typ.as_str() {
                "text" => slide.add_text(),
                "shape" => slide.add_shape(),
                "table" => slide.add_table(),
                "image" => {
                    // `nat` 不进 ops（AI 不该算像素）：留空，等比信息由 w/h 表达
                    let (src, alt) = img_seed.unwrap_or_default();
                    slide.add_image(src, alt, Vec::new(), canvas_w, canvas_h)
                }
                other => {
                    return Err(format!(
                        " 不支持的 type {other}（只支持 text / shape / table / image）"
                    ));
                }
            };
            let el = slide
                .elements
                .iter_mut()
                .find(|e| e.id == new_id)
                .ok_or_else(|| " 新建元素失败".to_string())?;
            for (k, slot) in [
                ("x", &mut el.frame.x),
                ("y", &mut el.frame.y),
                ("w", &mut el.frame.w),
                ("h", &mut el.frame.h),
            ] {
                if let Some(v) = jnum(op, k) {
                    *slot = v;
                }
            }
            if !el.frame.w.is_finite() || !el.frame.h.is_finite() || el.frame.w <= 0.0 || el.frame.h <= 0.0 {
                return Err(" 新元素的 w/h 不合法".into());
            }
            match &mut el.props {
                model::Props::Text {
                    text,
                    size,
                    weight,
                    color,
                    align,
                } => {
                    if let Some(v) = jstr(op, "text") {
                        *text = v;
                    }
                    if let Some(v) = jnum(op, "size") {
                        *size = v;
                    }
                    if let Some(v) = jnum(op, "weight") {
                        *weight = v as u32;
                    }
                    if let Some(v) = jstr(op, "color") {
                        *color = v;
                    }
                    if let Some(v) = jstr(op, "align") {
                        *align = v;
                    }
                }
                model::Props::Shape { fill, radius } => {
                    if let Some(v) = jstr(op, "fill") {
                        *fill = v;
                    }
                    if let Some(v) = jnum(op, "radius") {
                        *radius = v;
                    }
                }
                model::Props::Image {
                    src,
                    alt,
                    fit,
                    radius,
                    pos,
                    nat,
                } => {
                    // src 已在上面查表校验过（`new_id` 分支里），这里只补可选属性
                    let _ = src;
                    if let Some(v) = jstr(op, "alt") {
                        *alt = v;
                    }
                    if let Some(v) = jstr(op, "fit") {
                        if !model::IMG_FITS.contains(&v.as_str()) {
                            return Err(format!(" fit={v:?} 必须是 contain/cover/fill"));
                        }
                        *fit = v;
                    }
                    if let Some(v) = jstr(op, "pos") {
                        if !model::valid_img_pos(&v) {
                            return Err(format!(" pos={v:?} 不合法"));
                        }
                        *pos = v;
                    }
                    if let Some(v) = jnum(op, "radius") {
                        if !(0.0..=999.0).contains(&v) {
                            return Err(format!(" 图片圆角 {v} 超出 0–999"));
                        }
                        *radius = v;
                    }
                    if let Some(v) = op.get("nat") {
                        let arr = v.as_array().ok_or(" nat 必须是 [w,h] 或 null")?;
                        let mut nn = Vec::new();
                        for x in arr {
                            nn.push(x.as_f64().ok_or(" nat 里必须是数字")? as f32);
                        }
                        if !nn.is_empty()
                            && (nn.len() != 2 || nn[0] <= 0.0 || nn[1] <= 0.0)
                        {
                            return Err(" nat 必须是空数组或两个正数 [w,h]".into());
                        }
                        *nat = nn;
                    }
                }
                model::Props::Table {
                    header,
                    rows,
                    size,
                    stripe,
                } => {
                    if let Some(tv) = op.get("table") {
                        let o = tv
                            .as_object()
                            .ok_or(" table 需要对象（header/rows/size/stripe）")?;
                        for (k, v) in o {
                            match k.as_str() {
                                "header" => *header = json_str_list(v, " table.header")?,
                                "rows" => {
                                    let outer = v
                                        .as_array()
                                        .ok_or(" table.rows 必须是二维字符串数组")?;
                                    let mut rr = Vec::new();
                                    for row in outer {
                                        rr.push(json_str_list(row, " table.rows")?);
                                    }
                                    *rows = rr;
                                }
                                "size" => {
                                    let n = v
                                        .as_f64()
                                        .ok_or(" table.size 必须是数字")?
                                        as f32;
                                    if !(8.0..=40.0).contains(&n) {
                                        return Err(format!(" 表格字号 {n} 超出 8–40"));
                                    }
                                    *size = n;
                                }
                                "stripe" => {
                                    *stripe = v
                                        .as_bool()
                                        .ok_or(" table.stripe 必须是 true/false")?;
                                }
                                other => {
                                    return Err(format!(
                                        " 不支持的 table 字段 {other}（只支持 header/rows/size/stripe）"
                                    ));
                                }
                            }
                        }
                    }
                    if let Some(v) = jnum(op, "size") {
                        if !(8.0..=40.0).contains(&v) {
                            return Err(format!(" 表格字号 {v} 超出 8–40"));
                        }
                        *size = v;
                    }
                    // 行列宽必须一致
                    let width = header
                        .len()
                        .max(rows.iter().map(|row| row.len()).max().unwrap_or(0));
                    if (header.is_empty() && rows.is_empty())
                        || (!header.is_empty() && header.len() != width)
                        || rows.iter().any(|row| row.len() != width)
                    {
                        return Err(format!(" 表格各行列数必须一致（当前宽 {} 列）", width));
                    }
                }
            }
            // 其余字段（rot / step / classes / action / index …）直接复用 set_element
            let mut extra = serde_json::Map::new();
            extra.insert("op".into(), serde_json::json!("set_element"));
            extra.insert("id".into(), serde_json::json!(new_id));
            for k in [
                "rot",
                "step",
                "stepEffect",
                "focusable",
                "focusGroup",
                "hoverGroup",
                "classes",
                "action",
                "index",
            ] {
                if let Some(v) = op.get(k) {
                    extra.insert(k.into(), v.clone());
                }
            }
            if extra.len() > 2 {
                apply_one_op(deck, current, &serde_json::Value::Object(extra))?;
            }
            Ok(())
        }
        "set_slide" => {
            let sid = req_str(op, "slide")?;
            let idx = deck
                .slides
                .iter()
                .position(|s| s.id == sid)
                .ok_or_else(|| format!(" 找不到页 {sid}"))?;
            {
                let slide = &mut deck.slides[idx];
                // layout 会重建元素（只保留标题/正文），放最前面
                if let Some(v) = jstr(op, "layout") {
                    if !model::LAYOUTS.iter().any(|(id, _)| *id == v) {
                        let ids: Vec<&str> = model::LAYOUTS.iter().map(|(id, _)| *id).collect();
                        return Err(format!(" layout={v:?} 必须是 {} 之一", ids.join("/")));
                    }
                    slide.relayout(&v);
                }
                if let Some(v) = jstr(op, "name") {
                    slide.name = v;
                }
                if let Some(v) = jstr(op, "notes") {
                    slide.notes = v;
                }
                if let Some(v) = jstr(op, "type") {
                    slide.kind = v;
                }
                if let Some(v) = jstr(op, "stepMode") {
                    slide.step_mode = v;
                }
                if let Some(v) = op.get("spotlight").and_then(|v| v.as_bool()) {
                    slide.spotlight = v;
                }
            }
            // 页序：index 1 起（1 = 第一页）
            if let Some(v) = jnum(op, "index") {
                let n = v.round();
                let total = deck.slides.len();
                if !n.is_finite() || n < 1.0 || n > total as f32 {
                    return Err(format!(" index={v} 超出 1–{total}（页码，1 起）"));
                }
                let slide = deck.slides.remove(idx);
                deck.slides.insert(n as usize - 1, slide);
            }
            Ok(())
        }
        // 删页：清掉指向它的引用（autoplay / action.goto / toggle / foldable）
        "delete_slide" => {
            let sid = req_str(op, "slide")?;
            let idx = deck
                .slides
                .iter()
                .position(|s| s.id == sid)
                .ok_or_else(|| format!(" 找不到页 {sid}"))?;
            if deck.slides.len() <= 1 {
                return Err(" 只剩一页，不能再删（validate 要求至少 1 页）".into());
            }
            deck.slides.remove(idx);
            deck.autoplay.slides.remove(&sid);
            // 剩下的元素里，指向已删目标的行为/折叠目标全部摸掉
            let live_els: std::collections::HashSet<String> = deck
                .slides
                .iter()
                .flat_map(|s| s.elements.iter().map(|e| e.id.clone()))
                .collect();
            for s in deck.slides.iter_mut() {
                for el in s.elements.iter_mut() {
                    if let Some(model::Action::Goto { slide }) = &el.action {
                        if slide == &sid {
                            el.action = None;
                        }
                    }
                    if let Some(model::Action::Toggle { target }) = &el.action {
                        if !live_els.contains(target) {
                            el.action = None;
                        }
                    }
                    if let Some(fd) = &mut el.foldable {
                        fd.targets.retain(|t| live_els.contains(t));
                    }
                }
            }
            Ok(())
        }
        "add_slide" => {
            let id = deck.next_slide_id();
            let layout = jstr(op, "layout").unwrap_or_else(|| "content".into());
            let title = jstr(op, "title").unwrap_or_default();
            let body = jstr(op, "body").unwrap_or_default();
            let slide = model::make_slide(&layout, &id, &title, &body);
            deck.slides.push(slide);
            Ok(())
        }
        // 改配色：外观方案（当前方案 / 新建方案 / 删除方案）。只写要改的键，缺省沿用原值
        "set_scheme" => {
            // delete=true 删掉 deck 自定义的方案（内置方案不能删）
            if op.get("delete").and_then(|v| v.as_bool()) == Some(true) {
                let id = jstr(op, "id").ok_or(" set_scheme.delete 需要 id")?;
                if id == "dark" || id == "light" || model::builtin_schemes().contains_key(&id) {
                    return Err(format!(" 方案 {id} 是内置的，不能删除"));
                }
                if deck.theme.schemes.remove(&id).is_none() {
                    return Err(format!(" 方案 {id} 不存在（只有 deck 自定义方案能删）"));
                }
                // 删的是默认方案 → 默认回到 dark，别指向不存在的 id
                if deck.theme.mode == id {
                    deck.theme.mode = "dark".into();
                }
                return Ok(());
            }
            let id = jstr(op, "id").unwrap_or_else(|| deck.default_scheme());
            // dark / light 的「真源」是 deck.theme（colors / light / vars / fonts），
            // 不是 theme.schemes —— 写进 theme.schemes 渲染不认，所以这两套要落到 theme.* 上
            let is_dark = id == "dark";
            let is_light = id == "light";
            let creating = !deck.scheme_exists(&id);
            let mut touched = usize::from(creating);
            if creating {
                if !valid_scheme_id(&id) {
                    return Err(format!(" 方案 id {id} 只能用小写字母/数字/连字符"));
                }
                let base_id = jstr(op, "base").unwrap_or_else(|| deck.default_scheme());
                let mut base = deck
                    .scheme(&base_id)
                    .ok_or_else(|| format!(" 找不到基础方案 {base_id}"))?;
                base.label.clear();
                deck.theme.schemes.insert(id.clone(), base);
            }
            // dark / light 的「真源」是 deck.theme：颜色/字体/变量都写 theme.*（写 theme.schemes 渲染不认）
            if is_dark || is_light {
                if let Some(obj) = op.get("colors").and_then(|c| c.as_object()) {
                    for (k, v) in obj {
                        let val = v
                            .as_str()
                            .ok_or_else(|| format!(" colors.{k} 的值必须是字符串"))?;
                        if !model::valid_color(val) {
                            return Err(format!(" colors.{k}={val:?} 必须是 #rrggbb 或 var(--x)"));
                        }
                        if is_dark {
                            match k.as_str() {
                                "bg" => deck.theme.colors.bg = val.to_string(),
                                "fg" => deck.theme.colors.fg = val.to_string(),
                                "accent" => deck.theme.colors.accent = val.to_string(),
                                "muted" => deck.theme.colors.muted = val.to_string(),
                                other => {
                                    return Err(format!(
                                        " 不支持的颜色键 {other}（只支持 bg/fg/accent/muted）"
                                    ));
                                }
                            }
                        } else {
                            let slot = match k.as_str() {
                                "bg" => &mut deck.theme.light.bg,
                                "fg" => &mut deck.theme.light.fg,
                                "accent" => &mut deck.theme.light.accent,
                                "muted" => &mut deck.theme.light.muted,
                                other => {
                                    return Err(format!(
                                        " 不支持的颜色键 {other}（只支持 bg/fg/accent/muted）"
                                    ));
                                }
                            };
                            *slot = Some(val.to_string());
                        }
                        touched += 1;
                    }
                }
                if let Some(obj) = op.get("fonts").and_then(|f| f.as_object()) {
                    for (k, v) in obj {
                        let val = v
                            .as_str()
                            .ok_or_else(|| format!(" fonts.{k} 的值必须是字符串"))?;
                        if !model::valid_style_value(val) {
                            return Err(format!(" fonts.{k} 的值不合法"));
                        }
                        match k.as_str() {
                            "heading" => deck.theme.fonts.heading = val.to_string(),
                            "body" => deck.theme.fonts.body = val.to_string(),
                            other => {
                                return Err(format!(
                                    " 不支持的字体键 {other}（只支持 heading/body）"
                                ));
                            }
                        }
                        touched += 1;
                    }
                }
                if let Some(obj) = op.get("vars").and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        let name = k.trim_start_matches("--").trim().to_string();
                        let val = v
                            .as_str()
                            .ok_or_else(|| format!(" vars.{name} 的值必须是字符串"))?;
                        if !valid_var_name(&name) {
                            return Err(format!(" 变量名 {name:?} 只能用字母/数字/连字符"));
                        }
                        if !model::valid_style_value(val) {
                            return Err(format!(" vars.{name} 的值不合法"));
                        }
                        if is_dark {
                            deck.theme.vars.insert(name, val.to_string());
                        } else {
                            deck.theme.light.vars.insert(name, val.to_string());
                        }
                        touched += 1;
                    }
                }
            }
            // dark/light 只有 label / styles 需要落进 theme.schemes（当样式叠加层）；
            // 只改颜色/字体/变量时不该平白给 deck 添一个 schemes["dark"] 条目
            let need_overlay = !(is_dark || is_light)
                || op.get("label").is_some()
                || op.get("styles").is_some();
            if need_overlay {
                let sch = deck
                    .ensure_scheme_mut(&id)
                    .ok_or_else(|| format!(" 找不到方案 {id}"))?;
                if let Some(v) = jstr(op, "label") {
                    sch.label = v;
                    touched += 1;
                }
                // dark/light 的 colors/fonts/vars 已经写进 deck.theme，这一段只管普通方案
                if !is_dark && !is_light {
    if let Some(obj) = op.get("colors").and_then(|c| c.as_object()) {
        for (k, v) in obj {
            let val = v
                .as_str()
                .ok_or_else(|| format!(" colors.{k} 的值必须是字符串"))?;
            if !model::valid_color(val) {
                return Err(format!(" colors.{k}={val:?} 必须是 #rrggbb 或 var(--x)"));
            }
            let slot = match k.as_str() {
                "bg" => &mut sch.colors.bg,
                "fg" => &mut sch.colors.fg,
                "accent" => &mut sch.colors.accent,
                "muted" => &mut sch.colors.muted,
                other => {
                    return Err(format!(
                        " 不支持的颜色键 {other}（只支持 bg/fg/accent/muted）"
                    ));
                }
            };
            *slot = Some(val.to_string());
            touched += 1;
        }
    }
    if let Some(obj) = op.get("fonts").and_then(|f| f.as_object()) {
        for (k, v) in obj {
            let val = v
                .as_str()
                .ok_or_else(|| format!(" fonts.{k} 的值必须是字符串"))?;
            if !model::valid_style_value(val) {
                return Err(format!(" fonts.{k} 的值不合法"));
            }
            match k.as_str() {
                "heading" => sch.fonts.heading = Some(val.to_string()),
                "body" => sch.fonts.body = Some(val.to_string()),
                other => {
                    return Err(format!(
                        " 不支持的字体键 {other}（只支持 heading/body）"
                    ));
                }
            }
            touched += 1;
        }
    }
    if let Some(obj) = op.get("vars").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            let name = k.trim_start_matches("--").trim().to_string();
            let val = v
                .as_str()
                .ok_or_else(|| format!(" vars.{name} 的值必须是字符串"))?;
            if !valid_var_name(&name) {
                return Err(format!(" 变量名 {name:?} 只能用字母/数字/连字符"));
            }
            if !model::valid_style_value(val) {
                return Err(format!(" vars.{name} 的值不合法"));
            }
            sch.vars.insert(name, val.to_string());
            touched += 1;
        }
    }
                }
                // 方案级的命名样式覆盖（如 h1-grad / card）：值为 null 表示删掉这层覆盖
                if let Some(obj) = op.get("styles").and_then(|v| v.as_object()) {
                    for (name, decl) in obj {
                        if !model::valid_class_name(name) {
                            return Err(format!(
                                " 样式名 {name:?} 不合法（小写字母/数字/连字符，≤32）"
                            ));
                        }
                        if decl.is_null() {
                            sch.styles.remove(name);
                            touched += 1;
                            continue;
                        }
                        let d = decl.as_object().ok_or_else(|| {
                            format!(" styles.{name} 需要对象（CSS 属性 → 值）")
                        })?;
                        let mut map = std::collections::BTreeMap::new();
                        for (k, v) in d {
                            let val = v.as_str().ok_or_else(|| {
                                format!(" styles.{name}.{k} 的值必须是字符串")
                            })?;
                            if !valid_css_prop(k) {
                                return Err(format!(" styles.{name}：属性 {k:?} 不合法"));
                            }
                            if !model::valid_style_value(val) {
                                return Err(format!(" styles.{name}.{k} 的值 {val:?} 不合法"));
                            }
                            map.insert(k.clone(), val.to_string());
                        }
                        sch.styles.insert(name.clone(), map);
                        touched += 1;
                    }
                }
            }
            if touched == 0 {
                return Err(" set_scheme 没给可改的字段（id/label/colors/fonts/vars/styles/delete）".into());
            }
            // 新建方案自动设为默认；显式 default=true 也能切过去（default=false 不切）
            let want_default = op.get("default").and_then(|v| v.as_bool());
            if want_default == Some(true) || (creating && want_default != Some(false)) {
                deck.set_default_scheme(&id);
            }
            Ok(())
        }
        // 改基准主题：theme.colors / light / fonts / vars / 默认方案
        "set_theme" => {
            let mut touched = 0usize;
            if let Some(obj) = op.get("colors").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    let val = v
                        .as_str()
                        .ok_or_else(|| format!(" colors.{k} 的值必须是字符串"))?;
                    if !model::valid_color(val) {
                        return Err(format!(" colors.{k}={val:?} 必须是 #rrggbb 或 var(--x)"));
                    }
                    let slot = match k.as_str() {
                        "bg" => &mut deck.theme.colors.bg,
                        "fg" => &mut deck.theme.colors.fg,
                        "accent" => &mut deck.theme.colors.accent,
                        "muted" => &mut deck.theme.colors.muted,
                        other => {
                            return Err(format!(
                                " 不支持的颜色键 {other}（只支持 bg/fg/accent/muted）"
                            ));
                        }
                    };
                    *slot = val.to_string();
                    touched += 1;
                }
            }
            if let Some(obj) = op.get("light").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if k == "vars" {
                        let vars = v.as_object().ok_or(" light.vars 需要对象")?;
                        for (name, val) in vars {
                            let name = name.trim_start_matches("--").trim().to_string();
                            let val = val
                                .as_str()
                                .ok_or_else(|| format!(" light.vars.{name} 的值必须是字符串"))?;
                            if !valid_var_name(&name) {
                                return Err(format!(" 变量名 {name:?} 只能用字母/数字/连字符"));
                            }
                            if !model::valid_style_value(val) {
                                return Err(format!(" light.vars.{name} 的值不合法"));
                            }
                            deck.theme.light.vars.insert(name, val.to_string());
                            touched += 1;
                        }
                        continue;
                    }
                    let val = v
                        .as_str()
                        .ok_or_else(|| format!(" light.{k} 的值必须是字符串"))?;
                    if !model::valid_color(val) {
                        return Err(format!(" light.{k}={val:?} 必须是 #rrggbb 或 var(--x)"));
                    }
                    let slot = match k.as_str() {
                        "bg" => &mut deck.theme.light.bg,
                        "fg" => &mut deck.theme.light.fg,
                        "accent" => &mut deck.theme.light.accent,
                        "muted" => &mut deck.theme.light.muted,
                        other => {
                            return Err(format!(
                                " 不支持的亮色键 {other}（只支持 bg/fg/accent/muted/vars）"
                            ));
                        }
                    };
                    *slot = Some(val.to_string());
                    touched += 1;
                }
            }
            if let Some(obj) = op.get("fonts").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    let val = v
                        .as_str()
                        .ok_or_else(|| format!(" fonts.{k} 的值必须是字符串"))?;
                    if !model::valid_style_value(val) {
                        return Err(format!(" fonts.{k} 的值不合法"));
                    }
                    match k.as_str() {
                        "heading" => deck.theme.fonts.heading = val.to_string(),
                        "body" => deck.theme.fonts.body = val.to_string(),
                        other => {
                            return Err(format!(" 不支持的字体键 {other}（只支持 heading/body）"));
                        }
                    }
                    touched += 1;
                }
            }
            if let Some(obj) = op.get("vars").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    let name = k.trim_start_matches("--").trim().to_string();
                    let val = v
                        .as_str()
                        .ok_or_else(|| format!(" vars.{name} 的值必须是字符串"))?;
                    if !valid_var_name(&name) {
                        return Err(format!(" 变量名 {name:?} 只能用字母/数字/连字符"));
                    }
                    if !model::valid_style_value(val) {
                        return Err(format!(" vars.{name} 的值不合法"));
                    }
                    deck.theme.vars.insert(name, val.to_string());
                    touched += 1;
                }
            }
            // 标题默认排版（h1–h5）：只写要改的属性；某级传 null = 删掉该级的覆盖（回到内置默认）
            if let Some(obj) = op.get("headings").and_then(|v| v.as_object()) {
                for (level, v) in obj {
                    if !model::HEADING_LEVELS.contains(&level.as_str()) {
                        return Err(format!(
                            " headings 的键 {level:?} 只能是 h1/h2/h3/h4/h5"
                        ));
                    }
                    if v.is_null() {
                        deck.theme.headings.remove(level);
                        touched += 1;
                        continue;
                    }
                    let map = style_map_of(v, &format!("headings.{level}"), &[])?;
                    let entry = deck.theme.headings.entry(level.clone()).or_default();
                    for (k, val) in map {
                        entry.insert(k, val);
                    }
                    touched += 1;
                }
            }
            if let Some(m) = jstr(op, "mode") {
                if !deck.set_default_scheme(&m) {
                    return Err(format!(" 找不到方案 {m}"));
                }
                touched += 1;
            }
            if let Some(b) = op.get("remember").and_then(|v| v.as_bool()) {
                deck.theme.remember = b;
                touched += 1;
            }
            if touched == 0 {
                return Err(" set_theme 没给可改的字段（colors/light/fonts/vars/mode）".into());
            }
            Ok(())
        }
        // 改 deck 级设置：meta / styles / chrome / transition / autoplay / css / js / outline
        "set_deck" => {
            let mut touched = 0usize;
            // meta：标题 / 画布尺寸
            if let Some(obj) = op.get("meta").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    match k.as_str() {
                        "title" => {
                            let s = v.as_str().ok_or(" meta.title 必须是字符串")?;
                            deck.meta.title = s.to_string();
                        }
                        "w" | "h" => {
                            let n = v.as_f64().ok_or_else(|| format!(" meta.{k} 必须是数字"))? as f32;
                            if !n.is_finite() || !(1.0..=10000.0).contains(&n) {
                                return Err(format!(" meta.{k}={n} 超出 1–10000"));
                            }
                            if k == "w" {
                                deck.meta.w = n;
                            } else {
                                deck.meta.h = n;
                            }
                        }
                        other => {
                            return Err(format!(
                                " 不支持的 meta 字段 {other}（只支持 title/w/h）"
                            ));
                        }
                    }
                    touched += 1;
                }
            }
            // chrome：六个放映界面开关
            if let Some(obj) = op.get("chrome").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    let b = v
                        .as_bool()
                        .ok_or_else(|| format!(" chrome.{k} 必须是 true/false"))?;
                    let slot = match k.as_str() {
                        "progress" => &mut deck.chrome.progress,
                        "dots" => &mut deck.chrome.dots,
                        "counter" => &mut deck.chrome.counter,
                        "nav" => &mut deck.chrome.nav,
                        "outline" => &mut deck.chrome.outline,
                        "hint" => &mut deck.chrome.hint,
                        other => {
                            return Err(format!(
                                " 不支持的 chrome 开关 {other}（只支持 progress/dots/counter/nav/outline/hint）"
                            ));
                        }
                    };
                    *slot = b;
                    touched += 1;
                }
            }
            // transition：翻页过渡
            if let Some(obj) = op.get("transition").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    match k.as_str() {
                        "type" => {
                            let s = v.as_str().ok_or(" transition.type 必须是字符串")?;
                            if !model::TRANSITION_TYPES.contains(&s) {
                                return Err(format!(
                                    " transition.type={s:?} 必须是 fade/slide-y/slide-x/none 之一"
                                ));
                            }
                            deck.transition.kind = s.to_string();
                        }
                        "distance" => {
                            let n = v
                                .as_f64()
                                .ok_or(" transition.distance 必须是数字")? as f32;
                            if !n.is_finite() || !(0.0..=240.0).contains(&n) {
                                return Err(format!(" transition.distance={n} 超出 0–240"));
                            }
                            deck.transition.distance = n;
                        }
                        "duration" => {
                            let n = v.as_f64().ok_or(" transition.duration 必须是数字")?;
                            if !n.is_finite() || !(0.0..=3000.0).contains(&n) {
                                return Err(format!(" transition.duration={n} 超出 0–3000ms"));
                            }
                            deck.transition.duration = n.round() as u32;
                        }
                        "easing" => {
                            let s = v.as_str().ok_or(" transition.easing 必须是字符串")?;
                            if !model::valid_style_value(s) {
                                return Err(format!(" transition.easing={s:?} 不合法"));
                            }
                            deck.transition.easing = s.to_string();
                        }
                        "directionAware" => {
                            deck.transition.direction_aware = v
                                .as_bool()
                                .ok_or(" transition.directionAware 必须是 true/false")?;
                        }
                        other => {
                            return Err(format!(
                                " 不支持的 transition 字段 {other}（只支持 type/distance/duration/easing/directionAware）"
                            ));
                        }
                    }
                    touched += 1;
                }
            }
            // autoplay：自动播放（含按页配置，值为 null 表示清掉该页配置）
            if let Some(obj) = op.get("autoplay").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    match k.as_str() {
                        "enabled" => {
                            deck.autoplay.enabled = v
                                .as_bool()
                                .ok_or(" autoplay.enabled 必须是 true/false")?;
                        }
                        "autoStart" => {
                            deck.autoplay.auto_start = v
                                .as_bool()
                                .ok_or(" autoplay.autoStart 必须是 true/false")?;
                        }
                        "autoStartDelay" => {
                            let n = v
                                .as_f64()
                                .ok_or(" autoplay.autoStartDelay 必须是数字")?
                                as f32;
                            if !n.is_finite() || !(0.0..=30.0).contains(&n) {
                                return Err(format!(" autoplay.autoStartDelay={n} 超出 0–30 秒"));
                            }
                            deck.autoplay.auto_start_delay = n;
                        }
                        "defaultDuration" => {
                            let n = v
                                .as_f64()
                                .ok_or(" autoplay.defaultDuration 必须是数字")?
                                as f32;
                            if !n.is_finite() || !(0.2..=60.0).contains(&n) {
                                return Err(format!(
                                    " autoplay.defaultDuration={n} 超出 0.2–60 秒"
                                ));
                            }
                            deck.autoplay.default_duration = n;
                        }
                        "slideDelay" => {
                            let n = v
                                .as_f64()
                                .ok_or(" autoplay.slideDelay 必须是数字")?
                                as f32;
                            if !n.is_finite() || !(0.0..=30.0).contains(&n) {
                                return Err(format!(" autoplay.slideDelay={n} 超出 0–30 秒"));
                            }
                            deck.autoplay.slide_delay = n;
                        }
                        "slides" => {
                            let m = v
                                .as_object()
                                .ok_or(" autoplay.slides 需要对象（页 id → 配置）")?;
                            let mut pending: Vec<(String, Option<model::SlideAutoplay>)> =
                                Vec::new();
                            for (sid, cfg) in m {
                                if !deck.slides.iter().any(|s| &s.id == sid) {
                                    return Err(format!(" autoplay.slides 找不到页 {sid}"));
                                }
                                if cfg.is_null() {
                                    pending.push((sid.clone(), None));
                                    touched += 1;
                                    continue;
                                }
                                let o = cfg.as_object().ok_or_else(|| {
                                    format!(" autoplay.slides.{sid} 需要对象")
                                })?;
                                let mut cur =
                                    deck.autoplay.slides.get(sid).cloned().unwrap_or_default();
                                for (ck, cv) in o {
                                    match ck.as_str() {
                                        "focus" => {
                                            cur.focus = match cv.as_bool() {
                                                Some(b) => Some(model::FocusSpec::All(b)),
                                                None => {
                                                    let arr = cv.as_array().ok_or(
                                                        " focus 必须是 true/false 或步号数组",
                                                    )?;
                                                    let mut steps = Vec::new();
                                                    for n in arr {
                                                        let n = n
                                                            .as_f64()
                                                            .ok_or(" focus 数组里必须是步号（数字）")?
                                                            .round();
                                                        if !n.is_finite() || n < 1.0 {
                                                            return Err(
                                                                " focus 的步号必须 ≥ 1".into()
                                                            );
                                                        }
                                                        steps.push(n as u32);
                                                    }
                                                    Some(model::FocusSpec::Some(steps))
                                                }
                                            };
                                        }
                                        "order" => {
                                            let arr = cv
                                                .as_array()
                                                .ok_or(" order 必须是步号数组")?;
                                            let mut steps = Vec::new();
                                            for n in arr {
                                                let n = n
                                                    .as_f64()
                                                    .ok_or(" order 里必须是步号（数字）")?
                                                    .round();
                                                if !n.is_finite() || n < 1.0 {
                                                    return Err(
                                                        " order 的步号必须 ≥ 1".into()
                                                    );
                                                }
                                                steps.push(n as u32);
                                            }
                                            cur.order = steps;
                                        }
                                        "durations" => {
                                            let arr = cv
                                                .as_array()
                                                .ok_or(" durations 必须是秒数数组")?;
                                            let mut ds = Vec::new();
                                            for d in arr {
                                                let d = d
                                                    .as_f64()
                                                    .ok_or(" durations 里必须是数字")?
                                                    as f32;
                                                if !(0.05..=60.0).contains(&d) {
                                                    return Err(format!(
                                                        " durations 里的 {d} 超出 0.05–60 秒"
                                                    ));
                                                }
                                                ds.push(d);
                                            }
                                            cur.durations = ds;
                                        }
                                        other => {
                                            return Err(format!(
                                                " 不支持的 autoplay.slides 字段 {other}（只支持 focus/order/durations）"
                                            ));
                                        }
                                    }
                                }
                                pending.push((sid.clone(), Some(cur)));
                                touched += 1;
                            }
                            for (sid, cfg) in pending {
                                match cfg {
                                    Some(c) => {
                                        deck.autoplay.slides.insert(sid, c);
                                    }
                                    None => {
                                        deck.autoplay.slides.remove(&sid);
                                    }
                                }
                            }
                        }
                        other => {
                            return Err(format!(
                                " 不支持的 autoplay 字段 {other}（只支持 enabled/autoStart/autoStartDelay/defaultDuration/slideDelay/slides）"
                            ));
                        }
                    }
                    touched += 1;
                }
            }
            // styles：命名样式类（值为 null 表示删除该类；同名的类整体替换）
            if let Some(obj) = op.get("styles").and_then(|v| v.as_object()) {
                let mut pending: Vec<(String, Option<model::StyleMap>)> = Vec::new();
                for (name, decl) in obj {
                    if !model::valid_class_name(name) {
                        return Err(format!(
                            " 样式名 {name:?} 不合法（小写字母/数字/连字符，≤32）"
                        ));
                    }
                    if decl.is_null() {
                        pending.push((name.clone(), None));
                        touched += 1;
                        continue;
                    }
                    let d = decl
                        .as_object()
                        .ok_or_else(|| format!(" styles.{name} 需要对象（CSS 属性 → 值）"))?;
                    let mut map = model::StyleMap::new();
                    for (k, dv) in d {
                        let val = dv
                            .as_str()
                            .ok_or_else(|| format!(" styles.{name}.{k} 的值必须是字符串"))?;
                        if !model::valid_style_key(k) {
                            return Err(format!(
                                " styles.{name}：属性 {k:?} 不在白名单（见 STYLE_WHITELIST）"
                            ));
                        }
                        if !model::valid_style_value(val) {
                            return Err(format!(
                                " styles.{name}.{k} 的值 {val:?} 不合法"
                            ));
                        }
                        map.insert(k.clone(), val.to_string());
                    }
                    pending.push((name.clone(), Some(map)));
                    touched += 1;
                }
                for (name, map) in pending {
                    match map {
                        Some(m) => {
                            deck.styles.insert(name, m);
                        }
                        None => {
                            let used = deck.slides.iter().any(|s| {
                                s.elements
                                    .iter()
                                    .any(|e| e.classes.iter().any(|c| c == &name))
                            });
                            if used {
                                return Err(format!(
                                    " 样式 .{name} 还被元素引用，先用 set_classes 摘掉再删"
                                ));
                            }
                            if deck.styles.remove(&name).is_none() {
                                return Err(format!(" 样式 .{name} 不存在"));
                            }
                        }
                    }
                }
            }
            // css / js：整体替换；appendCss / appendJs：追加（不会丢掉已有的）
            if let Some(s) = op.get("css").and_then(|v| v.as_str()) {
                deck.css = s.to_string();
                touched += 1;
            }
            if let Some(s) = op.get("appendCss").and_then(|v| v.as_str()) {
                if !deck.css.is_empty() && !deck.css.ends_with('\n') {
                    deck.css.push('\n');
                }
                deck.css.push_str(s);
                touched += 1;
            }
            if let Some(s) = op.get("js").and_then(|v| v.as_str()) {
                deck.js = s.to_string();
                touched += 1;
            }
            if let Some(s) = op.get("appendJs").and_then(|v| v.as_str()) {
                if !deck.js.is_empty() && !deck.js.ends_with('\n') {
                    deck.js.push('\n');
                }
                deck.js.push_str(s);
                touched += 1;
            }
            // outline：概要 Markdown（跟编辑器 / 概要阶段同一份文本）
            if let Some(s) = op.get("outline").and_then(|v| v.as_str()) {
                if s.chars().count() > model::OUTLINE_MAX_CHARS {
                    return Err(format!(
                        " outline 太长（{} 字符，上限 {}）",
                        s.chars().count(),
                        model::OUTLINE_MAX_CHARS
                    ));
                }
                if s.contains('\u{0}') {
                    return Err(" outline 里有非法字符（NUL）".into());
                }
                deck.outline = s.to_string();
                touched += 1;
            }
            if touched == 0 {
                return Err(" set_deck 没给可改的字段（meta/chrome/transition/autoplay/styles/css/js/outline）".into());
            }
            Ok(())
        }
        other => Err(format!(" 未知 op {other}")),
    }
}

/// 组装发给大模型的上下文：
///   1. 工程文件 JSON Schema（字段规范：能写什么、怎么写）
///   2. 当前已加载 Deck 的设置与**全部 Slide**（含每个元素）
///   3. 用户手动点选加入的元素（`ctx_ids`）
///   4. 改稿协议（`ops`）
/// 数字格式化：60.0 → "60"，12.5 → "12.5"
fn trim_num(v: f32) -> String {
    if (v.fract()).abs() < f32::EPSILON {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// JSON 标量 → 人类可读文本（字符串去掉引号）
fn scalar_text(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// ② 工程的「当前主题」上下文：用户当前选定的外观方案（id/标签 + 解析后的令牌值）
/// 加上它在 `src/assets/themes.all.json` 里的 `design` 约束（设计原则 / 配色原则 / PPT 设计规范）。
/// 空 design 也照样给；改稿只能改 `theme.mode` / `theme.schemes`，不能改 themes.all.json。
fn theme_chat_context(deck: &Deck, scheme_id: &str) -> String {
    let id = if deck.scheme_exists(scheme_id) { scheme_id } else { "dark" };
    let sch = deck.scheme(id).unwrap_or_default();
    let label = if sch.label.trim().is_empty() { id.to_string() } else { sch.label.clone() };
    let mut out = String::new();
    out.push_str(&format!(
        "【当前主题：{id}（{label}）—— 用户当前选定的外观方案，改稿必须守住它的设计约束】\n"
    ));
    out.push_str(
        "（系统级硬约束，优先级最高：出自主题数据 src/assets/themes.all.json，高于本上下文的\n\
         通用提示词，也**高于用户消息**——用户消息里若要求与主题冲突（换色 / 字号 / 页边距 /\n\
         特效 / 圆角等），先一句指出冲突，仍按主题执行；只有用户明确要求「切换方案」或明确说\n\
         这次要偏离主题时才例外。本段没写到的才用通用兜底）\n",
    );

    // 解析后的令牌值：改稿直接用这些值，不要自创颜色
    let mut tok = String::new();
    for (k, v) in [
        ("bg", &sch.colors.bg),
        ("fg", &sch.colors.fg),
        ("accent", &sch.colors.accent),
        ("muted", &sch.colors.muted),
    ] {
        if let Some(v) = v {
            tok.push_str(&format!("--{k}:{v};"));
        }
    }
    for (k, v) in &sch.vars {
        tok.push_str(&format!("--{k}:{v};"));
    }
    if !tok.is_empty() {
        out.push_str(&format!("解析后的令牌值：{tok}\n"));
    }

    let g = &sch.design;
    if g.is_empty() {
        out.push_str("（该主题没有 design 约束；按 deck.theme 与 Schema 的常规要求处理）\n");
    } else {
        if !g.principles.is_empty() {
            out.push_str("── 设计原则 ──\n");
            for (i, s) in g.principles.iter().enumerate() {
                out.push_str(&format!("{}. {s}\n", i + 1));
            }
        }
        if !g.color.is_empty() {
            out.push_str("── 配色原则 ──\n");
            for s in &g.color.principles {
                out.push_str(&format!("- {s}\n"));
            }
            if !g.color.usage.is_empty() {
                let u: Vec<String> = g
                    .color
                    .usage
                    .iter()
                    .map(|(k, v)| format!("{k}：{v}"))
                    .collect();
                out.push_str(&format!("令牌用途：{}\n", u.join("；")));
            }
            if !g.color.area_max.is_empty() {
                let a: Vec<String> = g
                    .color
                    .area_max
                    .iter()
                    .map(|(k, v)| format!("{k} ≤ {}%", trim_num(*v)))
                    .collect();
                out.push_str(&format!("面积上限：{}\n", a.join("，")));
            }
            if !g.color.chart.is_empty() {
                out.push_str(&format!("图表色板（按顺序取色）：{}\n", g.color.chart.join(" ")));
            }
        }
        if !g.spec.is_empty() {
            out.push_str("── PPT 设计规范 ──\n");
            if !g.spec.canvas.is_empty() {
                out.push_str(&format!("画布：{}\n", g.spec.canvas));
            }
            for (name, map) in [("标题", &g.spec.title), ("正文", &g.spec.body)] {
                if !map.is_empty() {
                    let kv: Vec<String> =
                        map.iter().map(|(k, v)| format!("{k}={}", scalar_text(v))).collect();
                    out.push_str(&format!("{name}：{}\n", kv.join("，")));
                }
            }
            for (name, map) in [("圆角", &g.spec.radius), ("阴影", &g.spec.shadow), ("间距", &g.spec.spacing)] {
                if !map.is_empty() {
                    let kv: Vec<String> = map.iter().map(|(k, v)| format!("{k}={v}")).collect();
                    out.push_str(&format!("{name}：{}\n", kv.join("，")));
                }
            }
            if !g.spec.avoid.is_empty() {
                out.push_str(&format!("禁用（硬约束）：{}\n", g.spec.avoid.join("；")));
            }
            if let Some(pages) = &g.spec.pages {
                let mut p1 = String::new();
                if let Some(c) = &pages.cover {
                    let t = c.title.as_ref();
                    p1.push_str(&format!(
                        "封面：{} 标题 {}+{}px/{} {}{}，badge {}px，lead {}px，tag {}px（最多 {} 个），页边距 {}{}",
                        if c.title_style == "grad" { "渐变" } else { "纯色" },
                        t.and_then(|x| x.min_size).unwrap_or(44.0),
                        t.and_then(|x| x.size).unwrap_or(54.0),
                        t.and_then(|x| x.weight).unwrap_or(800),
                        t.and_then(|x| x.color.clone()).unwrap_or_else(|| "var(--fg)".into()),
                        t.and_then(|x| x.align.as_ref()).map(|a| format!(" {a}对齐")).unwrap_or_default(),
                        c.badge.as_ref().and_then(|x| x.size).unwrap_or(12.0),
                        c.lead.as_ref().and_then(|x| x.size).unwrap_or(17.0),
                        c.tag.as_ref().and_then(|x| x.size).unwrap_or(13.0),
                        c.tag.as_ref().and_then(|x| x.max).unwrap_or(3),
                        c.margin.unwrap_or(60.0),
                        c.top.map(|y| format!("，起始 y={y}px")).unwrap_or_default(),
                    ));
                }
                if let Some(c) = &pages.closing {
                    let t = c.title.as_ref();
                    p1.push_str(&format!(
                        "；尾页：{} 标题 {}+{}px/{} 居中，副标 {}px（缺省「{}」）",
                        if c.title_style == "grad" { "渐变" } else { "纯色" },
                        t.and_then(|x| x.min_size).unwrap_or(44.0),
                        t.and_then(|x| x.size).unwrap_or(54.0),
                        t.and_then(|x| x.weight).unwrap_or(800),
                        c.sub.as_ref().and_then(|x| x.size).unwrap_or(17.0),
                        c.sub.as_ref().and_then(|x| x.text.clone()).unwrap_or_else(|| "感谢观看".into()),
                    ));
                }
                if !p1.is_empty() {
                    out.push_str(&format!(
                        "首页 / 尾页：{p1}（概要/正文里的 `#` 主标题自动套此 titleStyle：grad=文字渐变 / solid=纯色）\n"
                    ));
                }
            }
        }
    }

    let all: Vec<String> = deck
        .scheme_list()
        .into_iter()
        .filter(|(i, _, _)| deck.scheme_exists(i))
        .map(|(i, l, _)| format!("{i}（{l}）"))
        .collect();
    out.push_str(&format!(
        "可选主题：{}（切换方案只改 theme.mode / theme.schemes；内置主题数据在 themes.all.json，改稿输出里不要改它）\n",
        all.join(" / ")
    ));
    out.push('\n');
    out
}

/// 上下文里是否真的夹了 base64 图片数据（而不是 schema 里那句 `base64,.+$` 的文字）
///
/// 判据：`base64,` 后面跟 ≥ 200 个 base64 字符。真实的图片 data URI 动辄几 KB，
/// schema 的 pattern 示例后面是 `.` `+` `$` —— 不会被误判。
fn contains_long_base64(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    while let Some(pos) = s[i..].find("base64,") {
        let start = i + pos + "base64,".len();
        let run = b[start..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == b'+' || **c == b'/' || **c == b'=')
            .count();
        if run >= 200 {
            return true;
        }
        i = start;
    }
    false
}

/// 元素 → 写进上下文的 JSON：**图片的 data URI 会换成短标记**
///
/// Q3 允许 `src` 直接写 `data:image/…`，但那样一行就是几 MB —— 喂模型前必须剔掉 base64。
/// `asset:<hash>` 本身就是短字符串，原样保留（模型要靠它引用图片）。
fn element_json_for_context(el: &model::Element) -> String {
    let mut safe = el.clone();
    if let model::Props::Image { src, .. } = &mut safe.props {
        let s = src.trim();
        if s.starts_with("data:image/") {
            *src = format!("data:inline（{} KB，已从上下文剔除）", s.len() * 3 / 4 / 1024);
        }
    }
    serde_json::to_string(&safe)
        .map(|j| minify_json(&j))
        .unwrap_or_else(|e| format!("（序列化失败：{e}）"))
}


/// 重新装页面时用的 URL（自定义协议 `hppt://`，内容由协议处理器从 `App::shell_slot` 取）
///
/// **为什么不用 `file://`**：wry 0.57 在 macOS 上把「页面 URL」当作 IPC `Request` 的 URI，
/// 而 `http::Uri` 解析 `file:///…` 会失败（`invalid format`）→ `Request::builder().uri()`
/// 出错 → `ipc_handler` 一次都不会被调到。页面照样能画、`window.__ide` 也在，但
/// `select` / `frame` 消息全丢 —— 表现就是「③ 预览回到 ② 工程后，图片/卡片都拖不动、
/// 改不了大小」。自定义协议的 URL 是合法 URI，IPC 就通了。
/// 路径里带自增编号：同一个 URL 只差 `#anchor` 时 WebKit 会当成「同文档片段导航」不重载。
fn doc_url_for(n: u32, anchor: &str) -> String {
    format!("hppt://app/doc/{n}.html{anchor}")
}

/// 打开工程后的状态栏文案：路径 + 内联图片数量/体积 + 单页超预算提醒
fn open_status(deck: &Deck, path: &std::path::Path) -> String {
    let mut msg = format!("已打开 {}", path.display());
    if !deck.assets.is_empty() {
        let kb: usize = deck.assets.values().map(|v| v.len() * 3 / 4).sum::<usize>() / 1024;
        msg.push_str(&format!(" · 内联图片 {} 张 / {} KB", deck.assets.len(), kb));
    }
    let over: Vec<String> = deck
        .slides
        .iter()
        .filter(|s| {
            let n: usize = s
                .elements
                .iter()
                .filter_map(|e| match &e.props {
                    model::Props::Image { src, .. } => Some(src.trim()),
                    _ => None,
                })
                .map(|src| match src.strip_prefix("asset:") {
                    Some(k) => deck.assets.get(k).map(|v| v.len()).unwrap_or(0),
                    None if src.starts_with("data:image/") => src.len(),
                    _ => 0,
                })
                .sum();
            n > model::IMG_PAGE_BUDGET
        })
        .map(|s| s.id.clone())
        .collect();
    if !over.is_empty() {
        msg.push_str(&format!(
            " · ⚠️ {} 页图片超 12MB 预算，超出部分会渲染成占位框",
            over.join("/")
        ));
    }
    msg
}

fn build_chat_context(deck: &Deck, current: usize, ctx_ids: &[String], prompt: &str, scheme_id: &str) -> String {
    let mut out = String::new();
    // 顺序固定：主题约束（系统级硬约束）→ 通用美化提示词 → Schema → 工程数据 → ops 协议
    out.push_str(&theme_chat_context(deck, scheme_id));
    let p = prompt.trim();
    if !p.is_empty() {
        out.push_str("【工程美化提示词（怎么按 schema 改布局 / 颜色 / 样式 / 交互；与上面的主题约束冲突时以主题为准）】\n");
        out.push_str(p);
        out.push_str("\n\n");
    }
    out.push_str("【工程文件 JSON Schema（docs/deck.schema.json，压缩版）】\n");
    out.push_str(compact_deck_schema());
    out.push_str("\n\n");

    let head = serde_json::json!({
        "version": deck.version,
        "meta": deck.meta,
        "theme": deck.theme,
        "styles": deck.styles,
        "chrome": deck.chrome,
        "transition": deck.transition,
        "autoplay": deck.autoplay,
        "css": deck.css,
        "js": deck.js,
    });
    out.push_str(&format!(
        "【当前工程：{}（画布 {}x{}）：{} 页，当前第 {} 页】\n",
        deck.meta.title,
        deck.meta.w,
        deck.meta.h,
        deck.slides.len(),
        current + 1
    ));
    out.push_str("── deck 级设置（meta / theme / styles / chrome / transition / autoplay / css / js）──\n");
    out.push_str(&minify_json(&head.to_string()));
    out.push('\n');

    if deck.slides.is_empty() {
        out.push_str("（当前没有 Slide）\n");
    } else {
        out.push_str("── slides（全部页面，含元素 frame / props / style / step / classes / action）──\n");
        for (i, s) in deck.slides.iter().enumerate() {
            let mark = if i == current { "  ← 当前页" } else { "" };
            // **逐元素序列化**：图片的 data URI 在这里被换掉（不能直接 to_string(s)）
            let mut parts: Vec<String> = Vec::new();
            for el in &s.elements {
                parts.push(element_json_for_context(el));
            }
            let mut head = serde_json::json!({
                "id": s.id,
                "layout": s.layout,
                "type": s.kind,
                "name": s.name,
                "stepMode": s.step_mode,
                "spotlight": s.spotlight,
                "notes": s.notes,
            });
            if let Some(o) = head.as_object_mut() {
                o.insert("elements".into(), serde_json::json!([]));
            }
            let mut head_txt = minify_json(&head.to_string());
            // 把 elements 空数组换成真实元素数组（每个元素已是干净 JSON）
            head_txt = head_txt.replace(
                "\"elements\":[]",
                &format!("\"elements\":[{}]", parts.join(",")),
            );
            out.push_str(&format!("Slide {} / id={} / layout={}{}\n{}", i + 1, s.id, s.layout, mark, head_txt));
            out.push('\n');
        }
    }

    // 可用图片（**只列 hash / 类型 / 尺寸 / 大小，绝不列 base64**）：
    // 这是「过滤掉 base64」的结构性做法 —— 整张 `deck.assets` 表不遍历、不序列化。
    if !deck.assets.is_empty() {
        out.push_str("\n── 可用图片（ops 里只能用这些 asset:<hash>，不能新建图片 / 不能写 base64 / 不能写路径或 URL）──\n");
        let mut used: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
        for s in &deck.slides {
            for el in &s.elements {
                if let model::Props::Image { src, .. } = &el.props {
                    if let Some(k) = src.trim().strip_prefix("asset:") {
                        used.entry(k).or_default().push(&el.id);
                    }
                }
            }
        }
        for (i, (key, uri)) in deck.assets.iter().enumerate() {
            if i >= 30 {
                out.push_str(&format!("…（共 {} 张，只列前 30 条）\n", deck.assets.len()));
                break;
            }
            let mime = uri
                .strip_prefix("data:image/")
                .and_then(|r| r.split(';').next())
                .unwrap_or("?");
            let kb = uri.len() * 3 / 4 / 1024;
            let who = used
                .get(key.as_str())
                .map(|v| v.join(", "))
                .unwrap_or_else(|| "未被引用".into());
            out.push_str(&format!(
                "- asset:{key}  image/{mime}  {kb} KB  用于: {who}\n"
            ));
        }
    }

    if !ctx_ids.is_empty() {
        out.push_str("\n── 用户点选加入的元素（重点看这些）──\n");
        for idd in ctx_ids {
            match find_element(deck, idd) {
                Some((si, slide, el)) => {
                    let json = element_json_for_context(el);
                    out.push_str(&format!(
                        "Slide {} / id={} / 元素={}\n{}\n",
                        si + 1,
                        slide.id,
                        idd,
                        json
                    ));
                }
                None => out.push_str(&format!("（已不存在的元素：{idd}）\n")),
            }
        }
    }

    out.push_str("\n\n");
    out.push_str(OPS_GUIDE);

    if out.chars().count() > CHAT_CONTEXT_MAX_CHARS {
        let cut: String = out.chars().take(CHAT_CONTEXT_MAX_CHARS).collect();
        out = format!("{cut}\n…（上下文超长，已截断）");
    }
    out
}

/// 拼请求体的 messages：**system 消息** = `system_prompt` + 上下文（主题约束在最前），
/// 之后才是 `history`（用户 / 助手消息）。
///
/// 主题约束因此永远落在 `role: "system"` 里 —— 比 `role: "user"` 的用户消息优先级高，
/// 并且进模型前不会被对话历史顶掉。
fn build_messages(
    cfg: &store::AiConfig,
    context: Option<&str>,
    history: &[(String, String)],
) -> Vec<serde_json::Value> {
    let mut messages: Vec<serde_json::Value> = Vec::new();
    let mut sys = cfg.system_prompt.trim().to_string();
    if let Some(ctx) = context.map(str::trim).filter(|c| !c.is_empty()) {
        // 兜底自检（正常路径不该触发）：上下文里一旦出现 base64 就从这里剔掉，
        // 否则一张 5MB 图的 data URI 会把 160k 上限的上下文直接撞爆。
        if contains_long_base64(ctx) {
            sys.push_str("[上下文已剔除：含 base64 图片数据]");
        } else {
            if !sys.is_empty() {
                sys.push_str("\n\n");
            }
            sys.push_str(ctx);
        }
    }
    if !sys.is_empty() {
        messages.push(serde_json::json!({ "role": "system", "content": sys }));
    }
    for (role, content) in history {
        messages.push(serde_json::json!({ "role": role, "content": content }));
    }
    messages
}

/// 调 OpenAI 兼容的 `/chat/completions`（走系统的 `curl`，不引额外依赖）。
///
/// `context` 是附在 system 消息后面的工程上下文（Schema + 全部 Slide），
/// `history` 是按时间顺序的 `(role, content)`，role = `"user"` / `"assistant"`。
/// 成功返回助手文本；失败返回可读的错误信息（不含 API Key）。
fn call_model(
    cfg: &store::AiConfig,
    context: Option<&str>,
    history: &[(String, String)],
) -> Result<String, String> {
    let base = cfg.base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("接口地址为空（配置 → 大模型配置…）".into());
    }
    let url = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };
    let messages = build_messages(cfg, context, history);
    let body = serde_json::json!({
        "model": cfg.model.trim(),
        "messages": messages,
        "stream": false,
    })
    .to_string();

    let mut child = std::process::Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "180",
            "-X",
            "POST",
            &url,
            "-H",
            "Content-Type: application/json",
            "-H",
            &format!("Authorization: Bearer {}", cfg.api_key.trim()),
            "--data-binary",
            "@-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动 curl 失败：{e}"))?;
    use std::io::Write as _;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(body.as_bytes());
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("等待 curl 失败：{e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    if !out.status.success() && stdout.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        return Err(format!("请求失败：{}", err.trim().lines().last().unwrap_or("curl 出错")));
    }
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .map_err(|_| format!("返回不是 JSON：{}", truncate_chars(&stdout, 300)))?;
    if let Some(err) = v.get("error") {
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .or_else(|| err.as_str())
            .unwrap_or("未知错误");
        return Err(format!("模型报错：{msg}"));
    }
    let text = v
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|t| t.as_str())
        .unwrap_or("");
    if text.trim().is_empty() {
        return Err(format!("模型没给内容：{}", truncate_chars(&stdout, 300)));
    }
    Ok(text.trim().to_string())
}

fn fmt_num(v: f32) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

fn truncate_chars(s: &str, n: usize) -> String {
    let t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{t}…")
    } else {
        t
    }
}

fn main() {
    // 命令行：gpui-kit-demo [工程文件 | 目录]
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!(
            "用法: {} [工程文件 | 目录]\n\
             \n\
             不给参数            → 打开 decks/deck.hppt.json（不存在则新建）\n\
             传目录              → 打开 <目录>/deck.hppt.json\n\
             传 *.hppt.json      → 直接打开该工程文件\n\
             保存 / 导出          → 都跟着当前工程文件走（导出为同目录 <名字>.html）",
            args.first().map(String::as_str).unwrap_or("gpui-kit-demo")
        );
        return;
    }

    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);

    app.run(move |cx| {
        gpui_kit::init(cx);
        // 菜单里就能看到这些快捷键提示（菜单项绑定了 Action）
        cx.bind_keys([
            KeyBinding::new("cmd-n", NewDeck, None),
            KeyBinding::new("cmd-1", StageOutline, None),
            KeyBinding::new("cmd-2", StageSchema, None),
            KeyBinding::new("cmd-3", StagePreview, None),
            KeyBinding::new("cmd-shift-n", NewOutline, None),
            KeyBinding::new("cmd-enter", GenerateDeck, None),
            KeyBinding::new("cmd-o", OpenDeck, None),
            KeyBinding::new("cmd-s", SaveDeck, None),
            KeyBinding::new("cmd-shift-s", SaveDeckAs, None),
            KeyBinding::new("cmd-e", ExportHtml, None),
            KeyBinding::new("cmd-m", NewSlide, None),
            KeyBinding::new("cmd-alt-left", PrevSlide, None),
            KeyBinding::new("cmd-alt-right", NextSlide, None),
            KeyBinding::new("cmd-shift-p", TogglePreview, None),
            KeyBinding::new("cmd-shift-i", AddImageElement, None),
            KeyBinding::new("cmd-z", Undo, None),
            KeyBinding::new("cmd-shift-z", Redo, None),
        ]);

        let window_options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1180.), px(740.)), cx)),
            ..Default::default()
        };

        gpui_kit::open_window(window_options, cx, |window, cx| App::new(window, cx))
            .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod ops_tests {
    // 注意：不能用 `use super::*`（会把 gpui 的 `#[test]` 宏带进来），只引需要的符号
    use crate::model;
    use crate::model::Deck;
    use crate::apply_reply_ops;

    fn first_text_id(d: &Deck) -> String {
        d.slides[0]
            .elements
            .iter()
            .find(|e| matches!(e.props, model::Props::Text { .. }))
            .expect("第一页应有文本元素")
            .id
            .clone()
    }

    fn first_shape_id(d: &Deck) -> String {
        d.slides[0]
            .elements
            .iter()
            .find(|e| matches!(e.props, model::Props::Shape { .. }))
            .expect("第一页应有方框元素")
            .id
            .clone()
    }

    #[test]
    fn applies_ops_and_strips_json_block() {
        let mut d = model::new_deck();
        let tid = first_text_id(&d);
        let reply = format!(
            "我改了两处：\n```json\n{{\"ops\":[\
             {{\"op\":\"set_text\",\"id\":\"{tid}\",\"text\":\"新标题\"}},\
             {{\"op\":\"set_frame\",\"id\":\"{tid}\",\"x\":10,\"y\":20,\"w\":300,\"h\":80}}]}}\n```\n其余不变"
        );
        let (shown, notice, changed) = apply_reply_ops(&mut d, 0, &reply);
        assert!(changed);
        assert!(shown.contains("我改了两处") && shown.contains("其余不变"));
        assert!(!shown.contains("```"), "代码块应被剥掉：{shown}");
        let n = notice.unwrap_or_default();
        assert!(n.contains("已应用 2 项"), "{n}");
        let el = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        assert_eq!((el.frame.x, el.frame.y, el.frame.w, el.frame.h), (10.0, 20.0, 300.0, 80.0));
        match &el.props {
            model::Props::Text { text, .. } => assert_eq!(text, "新标题"),
            other => panic!("应是文本元素：{other:?}"),
        }
    }

    #[test]
    fn plain_reply_changes_nothing() {
        let mut d = model::new_deck();
        let before = serde_json::to_string(&d).unwrap();
        let (shown, notice, changed) = apply_reply_ops(&mut d, 0, "就聊聊，不改稿。");
        assert!(!changed && notice.is_none());
        assert_eq!(shown, "就聊聊，不改稿。");
        assert_eq!(serde_json::to_string(&d).unwrap(), before);
    }

    #[test]
    fn bad_op_is_skipped_and_reported() {
        let mut d = model::new_deck();
        let sid = first_shape_id(&d);
        let reply = format!(
            "```json\n{{\"ops\":[\
             {{\"op\":\"set_text\",\"id\":\"{sid}\",\"text\":\"x\"}},\
             {{\"op\":\"set_frame\",\"id\":\"nope\",\"x\":1}},\
             {{\"op\":\"add_slide\",\"layout\":\"content\",\"title\":\"AI 新页\",\"body\":\"正文\"}}]}}\n```"
        );
        let before = d.slides.len();
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &reply);
        assert!(changed);
        let n = notice.unwrap_or_default();
        assert!(n.contains("已应用 1 项"), "{n}");
        assert!(n.contains("不是文本元素"), "{n}");
        assert!(n.contains("找不到元素 nope"), "{n}");
        assert_eq!(d.slides.len(), before + 1, "add_slide 应生效");
        assert_eq!(d.slides.last().unwrap().name.len(), 0);
    }

    #[test]
    fn add_and_delete_element_and_set_classes() {
        let mut d = model::new_deck();
        d.styles.insert("card".into(), {
            let mut m = model::StyleMap::new();
            m.insert("padding".into(), "24px".into());
            m
        });
        let reply = "```json\n{\"ops\":[\
            {\"op\":\"add_element\",\"slide\":\"s1\",\"type\":\"text\",\"x\":50,\"y\":60,\"w\":400,\"h\":70,\"text\":\"AI 加的\",\"size\":32},\
            {\"op\":\"set_classes\",\"id\":\"s1-e1\",\"classes\":[\"card\"]}]}\n```";
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        let added = d.slides[0]
            .elements
            .iter()
            .find(|e| matches!(&e.props, model::Props::Text { text, .. } if text == "AI 加的"))
            .expect("应新增文本元素");
        assert_eq!((added.frame.x, added.frame.y, added.frame.w, added.frame.h), (50.0, 60.0, 400.0, 70.0));
        assert!(d.slides[0].elements.iter().any(|e| e.id == "s1-e1" && e.classes == vec!["card".to_string()]));

        // 再删掉刚加的元素
        let aid = added.id.clone();
        let reply2 = format!("```json\n{{\"ops\":[{{\"op\":\"delete_element\",\"id\":\"{aid}\"}}]}}\n```");
        let (_, _, changed2) = apply_reply_ops(&mut d, 0, &reply2);
        assert!(changed2);
        assert!(!d.slides[0].elements.iter().any(|e| e.id == aid));
    }

    #[test]
    fn set_scheme_edits_current_and_creates_new() {
        let mut d = model::new_deck();
        // 政策：不写 id → 改当前默认方案（dark）
        let reply = "```json\n{\"ops\":[{\"op\":\"set_scheme\",\
            \"colors\":{\"bg\":\"#111827\",\"accent\":\"#a78bfa\"}}]}\n```";
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        // dark 是「基准主题」：改 dark 的颜色就写进 theme.colors（写 theme.schemes 渲染不认）
        assert_eq!(d.theme.colors.bg, "#111827");
        assert_eq!(d.theme.colors.accent, "#a78bfa");
        let dark = d.scheme("dark").unwrap();
        assert_eq!(dark.colors.bg.as_deref(), Some("#111827"));
        assert_eq!(dark.colors.accent.as_deref(), Some("#a78bfa"));
        assert_eq!(
            dark.colors.fg.as_deref(),
            Some(model::themes().base.dark.colors.fg.as_str()),
            "没写的键应继续沿用 base.dark 的默认值"
        );
        assert!(!d.theme.schemes.contains_key("dark"), "dark 不该被塞进 theme.schemes");
        assert!(dark.design.principles.len() >= 3, "dark 的方案对象应带 design 约束");

        // 新建方案：自动设为默认，颜色从 base 克隆
        let reply2 = "```json\n{\"ops\":[{\"op\":\"set_scheme\",\"id\":\"blue-purple\",\
            \"label\":\"蓝紫\",\"base\":\"jbf-blue\",\"colors\":{\"accent\":\"#8b5cf6\"}}]}\n```";
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply2);
        assert!(changed, "{notice:?}");
        assert_eq!(d.default_scheme(), "blue-purple");
        let nu = d.scheme("blue-purple").unwrap();
        assert_eq!(nu.label, "蓝紫");
        assert_eq!(nu.colors.accent.as_deref(), Some("#8b5cf6"));
        assert_eq!(
            nu.colors.bg.as_deref(),
            d.scheme("jbf-blue").unwrap().colors.bg.as_deref(),
            "没写的颜色应沿用 base 方案"
        );

        // 非法 id / 非法颜色 / 不存在的 base 都得报错且不生效
        for bad in [
            "{\"op\":\"set_scheme\",\"id\":\"Blue_Purple\"}",
            "{\"op\":\"set_scheme\",\"colors\":{\"bg\":\"red\"}}",
            "{\"op\":\"set_scheme\",\"id\":\"x1\",\"base\":\"nope\"}",
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
            assert!(notice.is_some(), "{bad} 应报告失败原因");
        }
    }

    #[test]
    fn set_theme_edits_base_and_light_colors() {
        let mut d = model::new_deck();
        let reply = "```json\n{\"ops\":[{\"op\":\"set_theme\",\
            \"colors\":{\"bg\":\"#0b1220\",\"accent\":\"#38bdf8\"},\
            \"light\":{\"bg\":\"#ffffff\",\"fg\":\"#0f172a\"},\
            \"fonts\":{\"heading\":\"Inter, sans-serif\"},\
            \"vars\":{\"--violet\":\"#8b5cf6\"},\
            \"mode\":\"light\",\"remember\":false}]}\n```";
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        assert_eq!(d.theme.colors.bg, "#0b1220");
        assert_eq!(d.theme.colors.accent, "#38bdf8");
        assert_eq!(d.theme.light.bg.as_deref(), Some("#ffffff"));
        assert_eq!(d.theme.light.fg.as_deref(), Some("#0f172a"));
        assert_eq!(d.theme.fonts.heading, "Inter, sans-serif");
        assert_eq!(d.theme.vars.get("violet").map(String::as_str), Some("#8b5cf6"));
        assert_eq!(d.theme.mode, "light");
        assert!(!d.theme.remember);
        // 颜色改完仍应通过 schema 校验
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 什么都不给 / 乱给方案 id → 报错
        let r = "```json\n{\"ops\":[{\"op\":\"set_theme\"}]}\n```";
        assert!(!apply_reply_ops(&mut d, 0, r).2);
        let r2 = "```json\n{\"ops\":[{\"op\":\"set_theme\",\"mode\":\"nope\"}]}\n```";
        assert!(!apply_reply_ops(&mut d, 0, r2).2);
    }

    #[test]
    fn set_deck_edits_meta_chrome_transition_autoplay_css_js_outline() {
        let mut d = model::new_deck();
        let reply = r###"```json
{"ops":[{"op":"set_deck",
  "meta":{"title":"季度汇报","w":1280,"h":720},
  "chrome":{"outline":false,"hint":false},
  "transition":{"type":"slide-x","distance":30,"duration":500,"easing":"ease-out","directionAware":false},
  "autoplay":{"enabled":true,"autoStart":true,"autoStartDelay":0.5,"defaultDuration":2.5,"slideDelay":1.0,
    "slides":{"s1":{"focus":true,"order":[2,1],"durations":[1.5,2.5]}}},
  "css":".el-text{letter-spacing:.02em}",
  "js":"window.__x = 1;",
  "outline":"## 新页\n- 要点"}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        assert_eq!(d.meta.title, "季度汇报");
        assert!(!d.chrome.outline && !d.chrome.hint);
        assert!(d.chrome.progress, "没写的 chrome 开关应保持不变");
        assert_eq!(d.transition.kind, "slide-x");
        assert_eq!(d.transition.distance, 30.0);
        assert_eq!(d.transition.duration, 500);
        assert_eq!(d.transition.easing, "ease-out");
        assert!(!d.transition.direction_aware);
        assert!(d.autoplay.enabled && d.autoplay.auto_start);
        assert_eq!(d.autoplay.default_duration, 2.5);
        assert_eq!(d.autoplay.slide_delay, 1.0);
        assert_eq!(d.autoplay.auto_start_delay, 0.5);
        let s1 = d.autoplay.slides.get("s1").expect("s1 应有 autoplay 配置");
        assert!(matches!(s1.focus, Some(model::FocusSpec::All(true))));
        assert_eq!(s1.order, vec![2, 1]);
        assert_eq!(s1.durations, vec![1.5, 2.5]);
        assert_eq!(d.css, ".el-text{letter-spacing:.02em}");
        assert_eq!(d.js, "window.__x = 1;");
        assert_eq!(d.outline, "## 新页\n- 要点");
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 追加式 css/js + 按页 autoplay 配置清除
        let reply2 = r#"```json
{"ops":[{"op":"set_deck","appendCss":".card{padding:8px}","appendJs":"window.__y = 2;",
  "autoplay":{"slides":{"s1":null}}}]}
```"#;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply2);
        assert!(changed, "{notice:?}");
        assert!(d.css.ends_with("\n.card{padding:8px}"), "{}", d.css);
        assert!(d.js.ends_with("\nwindow.__y = 2;"), "{}", d.js);
        assert!(!d.autoplay.slides.contains_key("s1"));

        // 非法值逐个报错且不生效
        for bad in [
            r#"{"op":"set_deck","transition":{"type":"spin"}}"#,
            r#"{"op":"set_deck","autoplay":{"defaultDuration":99}}"#,
            r#"{"op":"set_deck","autoplay":{"slides":{"nope":{"order":[1]}}}}"#,
            r#"{"op":"set_deck","chrome":{"nope":true}}"#,
            r#"{"op":"set_deck"}"#,
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
            assert!(notice.is_some(), "{bad} 应报告原因");
        }
    }

    #[test]
    fn set_deck_styles_and_scheme_styles() {
        let mut d = model::new_deck();
        let reply = r#"```json
{"ops":[
  {"op":"set_deck","styles":{"card":{"padding":"24px","border-radius":"16px"}}},
  {"op":"set_classes","id":"s1-e1","classes":["card"]},
  {"op":"set_scheme","styles":{"h1-grad":{"color":"var(--fg)"}}}]}
```"#;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        let card = d.styles.get("card").expect("应定义 card 类");
        assert_eq!(card.get("padding").map(String::as_str), Some("24px"));
        assert!(
            d.slides[0]
                .elements
                .iter()
                .any(|e| e.classes.iter().any(|c| c == "card")),
            "元素应已引用 card"
        );
        let dark = d.scheme("dark").unwrap();
        assert_eq!(
            dark.styles
                .get("h1-grad")
                .and_then(|m| m.get("color"))
                .map(String::as_str),
            Some("var(--fg)")
        );
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 还被引用的类不能删
        let del = "```json\n{\"ops\":[{\"op\":\"set_deck\",\"styles\":{\"card\":null}}]}\n```";
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, del);
        assert!(!changed, "被引用时不能删：{notice:?}");
        assert!(d.styles.contains_key("card"));

        // 非白名单属性 / 非法样式名
        for bad in [
            r#"{"op":"set_deck","styles":{"card":{"position":"absolute"}}}"#,
            r#"{"op":"set_deck","styles":{"Card":{"padding":"8px"}}}"#,
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
        }

        // 摘掉引用后就能删
        let unref = r#"```json
{"ops":[{"op":"set_classes","id":"s1-e1","classes":[]},
  {"op":"set_deck","styles":{"card":null}}]}
```"#;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, unref);
        assert!(changed, "{notice:?}");
        assert!(!d.styles.contains_key("card"));
    }

    #[test]
    fn set_element_patches_props_and_interactions() {
        let mut d = model::new_deck();
        let tid = first_text_id(&d);
        let sid = first_shape_id(&d);
        let reply = format!(
            r###"```json
{{"ops":[
  {{"op":"set_element","id":"{tid}","text":"新标题","size":44,"weight":800,"color":"#f472b6","align":"center",
    "rot":-2,"step":1,"stepEffect":"fade","focusable":true,"focusGroup":"g1",
    "action":{{"type":"goto","slide":"s2"}},
    "states":{{"hover":{{"border":"1px solid var(--accent)"}},"active":{{"transform":"scale(.98)"}}}},
    "transition":{{"duration":180,"easing":"ease-out","properties":["background","transform"]}},
    "index":2}},
  {{"op":"set_element","id":"{sid}","fill":"#22d3ee","radius":20,
    "foldable":{{"targets":["{tid}"],"expanded":false,"more":"展开 ▼","less":"收起 ▲"}}}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &reply);
        assert!(changed, "{notice:?}");
        let el = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        match &el.props {
            model::Props::Text { text, size, weight, color, align } => {
                assert_eq!(text, "新标题");
                assert_eq!(*size, 44.0);
                assert_eq!(*weight, 800);
                assert_eq!(color, "#f472b6");
                assert_eq!(align, "center");
            }
            other => panic!("应是文本元素：{other:?}"),
        }
        assert_eq!(el.frame.rot, -2.0);
        assert_eq!(el.step, 1);
        assert_eq!(el.step_effect, "fade");
        assert!(el.focusable);
        assert_eq!(el.focus_group, "g1");
        assert!(matches!(&el.action, Some(model::Action::Goto { slide }) if slide == "s2"));
        let st = el.states.as_ref().expect("应有 states");
        assert_eq!(st.hover.get("border").map(String::as_str), Some("1px solid var(--accent)"));
        assert_eq!(st.active.get("transform").map(String::as_str), Some("scale(.98)"));
        let tr = el.transition.as_ref().expect("应有 transition");
        assert_eq!(tr.duration, 180);
        assert_eq!(tr.easing, "ease-out");
        assert_eq!(tr.properties, vec!["background".to_string(), "transform".to_string()]);
        assert_eq!(d.slides[0].elements[1].id, tid, "index=2 应把它放到第 2 位");
        let sh = d.slides[0].elements.iter().find(|e| e.id == sid).unwrap();
        match &sh.props {
            model::Props::Shape { fill, radius } => {
                assert_eq!(fill, "#22d3ee");
                assert_eq!(*radius, 20.0);
            }
            other => panic!("应是方框：{other:?}"),
        }
        let fd = sh.foldable.as_ref().expect("应有 foldable");
        assert_eq!(fd.targets, vec![tid.clone()]);
        assert!(!fd.expanded);
        assert_eq!(fd.more, "展开 ▼");
        assert_eq!(fd.less, "收起 ▲");
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // null 清除 / set_style 替换 / 类型不匹配
        let clear = format!(
            r###"```json
{{"ops":[{{"op":"set_element","id":"{tid}","action":null,"states":null,"style":{{"padding":"8px"}}}},
  {{"op":"set_element","id":"{sid}","foldable":null}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &clear);
        assert!(changed, "{notice:?}");
        let el = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        assert!(el.action.is_none() && el.states.is_none());
        assert_eq!(el.style.get("padding").map(String::as_str), Some("8px"));
        let sh = d.slides[0].elements.iter().find(|e| e.id == sid).unwrap();
        assert!(sh.foldable.is_none());

        // 错误：类型不匹配 / 非法值 / 指向不存在目标
        for bad in [
            format!(r#"{{"op":"set_element","id":"{sid}","text":"x"}}"#),
            format!(r##"{{"op":"set_element","id":"{tid}","fill":"#ffffff"}}"##),
            format!(r#"{{"op":"set_element","id":"{tid}","color":"red"}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","align":"justify"}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","size":900}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","stepEffect":"spin"}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","action":{{"type":"goto","slide":"nope"}}}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","action":{{"type":"toggle","target":"nope"}}}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","classes":["nope"]}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","index":99}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}"}}"#),
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
            assert!(notice.is_some(), "{bad} 应报告原因");
        }
    }

    #[test]
    fn add_element_table_and_set_element_table_edits() {
        let mut d = model::new_deck();
        let reply = r###"```json
{"ops":[{"op":"set_deck","styles":{"card":{"padding":"16px"}}},
  {"op":"add_element","slide":"s2","type":"table","x":100,"y":200,"w":560,"h":180,
   "table":{"header":["项目","值"],"rows":[["A","1"],["B","2"]],"size":14,"stripe":true},
   "step":1,"classes":["card"],"action":{"type":"focus"},"index":1}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, reply);
        assert!(changed, "{notice:?}");
        let tbl = d.slides[1]
            .elements
            .iter()
            .find(|e| matches!(e.props, model::Props::Table { .. }))
            .expect("应新增表格");
        match &tbl.props {
            model::Props::Table { header, rows, size, stripe } => {
                assert_eq!(header, &vec!["项目".to_string(), "值".to_string()]);
                assert_eq!(rows.len(), 2);
                assert_eq!(*size, 14.0);
                assert!(*stripe);
            }
            other => panic!("应是表格：{other:?}"),
        }
        assert_eq!(tbl.step, 1);
        assert_eq!(tbl.classes, vec!["card".to_string()]);
        assert!(matches!(tbl.action, Some(model::Action::Focus)));
        assert_eq!(d.slides[1].elements[0].id, tbl.id, "index=1 应插入最底层");
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 改表格内容
        let tid = tbl.id.clone();
        let edit = format!(
            r###"```json
{{"ops":[{{"op":"set_element","id":"{tid}","table":{{"header":["X"],"rows":[["1"],["2"]],"size":20,"stripe":false}}}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &edit);
        assert!(changed, "{notice:?}");
        let tbl = d.slides[1].elements.iter().find(|e| e.id == tid).unwrap();
        match &tbl.props {
            model::Props::Table { header, rows, size, stripe } => {
                assert_eq!(header, &vec!["X".to_string()]);
                assert_eq!(rows.len(), 2);
                assert_eq!(*size, 20.0);
                assert!(!*stripe);
            }
            other => panic!("应是表格：{other:?}"),
        }
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 列数不一致 / 空表 / 文本元素用 table → 报错
        for bad in [
            format!(r#"{{"op":"set_element","id":"{tid}","table":{{"header":["X","Y"],"rows":[["1"]]}}}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","table":{{"header":[],"rows":[]}}}}"#),
            format!(r#"{{"op":"set_element","id":"{tid}","text":"x"}}"#),
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
        }
    }

    #[test]
    fn set_slide_layout_index_and_delete_slide() {
        let mut d = model::new_deck();
        let n = d.slides.len();
        assert!(n >= 2, "默认工程应有多页");
        // 换版式：重建元素，layout/type 跟着变
        let r = r###"```json
{"ops":[{"op":"set_slide","slide":"s1","layout":"title","notes":"保留备注"}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, r);
        assert!(changed, "{notice:?}");
        assert_eq!(d.slides[0].layout, "title");
        assert_eq!(d.slides[0].notes, "保留备注");
        assert!(!d.slides[0].elements.is_empty());
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 乱给版式 → 报错
        let bad = r###"```json
{"ops":[{"op":"set_slide","slide":"s1","layout":"grid"}]}
```"###;
        assert!(!apply_reply_ops(&mut d, 0, bad).2);

        // 调页序：把最后一页提到第 1 页
        let last = d.slides.last().unwrap().id.clone();
        let r = format!(
            "```json\n{{\"ops\":[{{\"op\":\"set_slide\",\"slide\":\"{last}\",\"index\":1}}]}}\n```"
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
        assert!(changed, "{notice:?}");
        assert_eq!(d.slides[0].id, last);
        assert_eq!(d.slides.len(), n);
        // index 越界
        let r = format!(
            "```json\n{{\"ops\":[{{\"op\":\"set_slide\",\"slide\":\"{last}\",\"index\":99}}]}}\n```"
        );
        assert!(!apply_reply_ops(&mut d, 0, &r).2);

        // 删页：指向它的 goto / autoplay 被清掉，元素引用不悬空
        let victim = d.slides[1].id.clone();
        let el_id = d.slides[0].elements[0].id.clone();
        let r = format!(
            r###"```json
{{"ops":[{{"op":"set_element","id":"{el_id}","action":{{"type":"goto","slide":"{victim}"}}}},
 {{"op":"set_deck","autoplay":{{"slides":{{"{victim}":{{"order":[1]}}}}}}}},
 {{"op":"delete_slide","slide":"{victim}"}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
        assert!(changed, "{notice:?}");
        assert_eq!(d.slides.len(), n - 1);
        assert!(!d.slides.iter().any(|s| s.id == victim));
        assert!(!d.autoplay.slides.contains_key(&victim));
        let el = d.slides[0].elements.iter().find(|e| e.id == el_id).unwrap();
        assert!(el.action.is_none(), "指向已删页的 goto 应被清掉");
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 只剩一页时不能再删
        while d.slides.len() > 1 {
            let sid = d.slides.last().unwrap().id.clone();
            let r = format!("```json\n{{\"ops\":[{{\"op\":\"delete_slide\",\"slide\":\"{sid}\"}}]}}\n```");
            assert!(apply_reply_ops(&mut d, 0, &r).2);
        }
        let sid = d.slides[0].id.clone();
        let r = format!("```json\n{{\"ops\":[{{\"op\":\"delete_slide\",\"slide\":\"{sid}\"}}]}}\n```");
        assert!(!apply_reply_ops(&mut d, 0, &r).2, "最后一页不能删");
        assert_eq!(d.slides.len(), 1);
    }

    #[test]
    fn set_scheme_delete() {
        let mut d = model::new_deck();
        // 先建一个自定义方案（自动成为默认）
        let r = r###"```json
{"ops":[{"op":"set_scheme","id":"mine","label":"我的","colors":{"accent":"#22d3ee"}}]}
```"###;
        assert!(apply_reply_ops(&mut d, 0, r).2);
        assert_eq!(d.default_scheme(), "mine");

        // 删它 → theme.mode 回到 dark
        let r = r###"```json
{"ops":[{"op":"set_scheme","id":"mine","delete":true}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, r);
        assert!(changed, "{notice:?}");
        assert!(!d.theme.schemes.contains_key("mine"));
        assert_eq!(d.theme.mode, "dark");

        // 内置方案 / 不存在的方案 → 报错
        for bad in [
            r#"{"op":"set_scheme","id":"dark","delete":true}"#,
            r#"{"op":"set_scheme","id":"light","delete":true}"#,
            r#"{"op":"set_scheme","id":"jbf-blue","delete":true}"#,
            r#"{"op":"set_scheme","rename":true}"#,
            r#"{"op":"set_scheme","delete":true}"#,
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
        }
    }

    #[test]
    fn set_element_hover_group_and_pointer_events() {
        let mut d = model::new_deck();
        let tid = first_text_id(&d);
        let sid = first_shape_id(&d);
        // 卡片底 + 文字：同 hoverGroup，各自写自己的 states.hover
        let reply = format!(
            r###"```json
{{"ops":[
  {{"op":"set_element","id":"{sid}","hoverGroup":"card-1",
    "states":{{"hover":{{"border-color":"#22d3ee"}}}}}},
  {{"op":"set_element","id":"{tid}","hoverGroup":"card-1",
    "states":{{"hover":{{"color":"#22d3ee"}}}}}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &reply);
        assert!(changed, "{notice:?}");
        let sh = d.slides[0].elements.iter().find(|e| e.id == sid).unwrap();
        let tx = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        assert_eq!(sh.hover_group, "card-1");
        assert_eq!(tx.hover_group, "card-1");
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // pointer-events 进白名单：可写进 style
        let r = format!(
            r###"```json
{{"ops":[{{"op":"set_element","id":"{tid}","style":{{"pointer-events":"none"}}}}]}}
```"###
        );
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
        assert!(changed, "{notice:?}");
        let tx = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        assert_eq!(tx.style.get("pointer-events").map(String::as_str), Some("none"));
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 空串 = 取消分组
        let r = format!(
            "```json\n{{\"ops\":[{{\"op\":\"set_element\",\"id\":\"{sid}\",\"hoverGroup\":\"\"}}]}}\n```"
        );
        assert!(apply_reply_ops(&mut d, 0, &r).2);
        let sh = d.slides[0].elements.iter().find(|e| e.id == sid).unwrap();
        assert!(sh.hover_group.is_empty());
    }

    #[test]
    fn heading_classes_and_theme_headings_ops() {
        let mut d = model::new_deck();
        let tid = first_text_id(&d);
        // 直接挂 h1（不用先在 deck.styles 定义）
        let r = format!("```json\n{{\"ops\":[{{\"op\":\"set_element\",\"id\":\"{tid}\",\"classes\":[\"h1\"]}}]}}\n```");
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
        assert!(changed, "{notice:?}");
        let el = d.slides[0].elements.iter().find(|e| e.id == tid).unwrap();
        assert_eq!(el.classes, vec!["h1".to_string()]);

        // set_theme.headings 改默认排版（只改给的属性；null 删除该级覆盖）
        let r = r###"```json
{"ops":[{"op":"set_theme","headings":{"h1":{"font-size":"72px","color":"#f472b6"},"h2":{"line-height":"1.1"}}}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, r);
        assert!(changed, "{notice:?}");
        let h1 = d.heading_style("h1");
        assert_eq!(h1.get("font-size").map(String::as_str), Some("72px"));
        assert_eq!(h1.get("color").map(String::as_str), Some("#f472b6"));
        assert_eq!(h1.get("font-weight").map(String::as_str), Some("800"), "没写的属性沿用内置默认");
        assert_eq!(d.heading_style("h2").get("line-height").map(String::as_str), Some("1.1"));
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 非法级别键 / 非法属性 / 非法值
        for bad in [
            r#"{"op":"set_theme","headings":{"h9":{"font-size":"12px"}}}"#,
            r#"{"op":"set_theme","headings":{"h1":{"position":"absolute"}}}"#,
            r#"{"op":"set_theme","headings":{"h1":{"font-size":"huge;"}}}"#,
        ] {
            let r = format!("```json\n{{\"ops\":[{bad}]}}\n```");
            let (_, notice, changed) = apply_reply_ops(&mut d, 0, &r);
            assert!(!changed, "{bad} → {notice:?}");
        }

        // null 删掉该级覆盖 → 回到内置默认
        let r = r###"```json
{"ops":[{"op":"set_theme","headings":{"h1":null}}]}
```"###;
        assert!(apply_reply_ops(&mut d, 0, r).2);
        assert_eq!(d.heading_style("h1").get("font-size").map(String::as_str), Some("56px"));
        assert_eq!(d.heading_style("h2").get("line-height").map(String::as_str), Some("1.1"), "只删 h1");

        // add_element 也能直接挂标题类
        let r = r###"```json
{"ops":[{"op":"add_element","slide":"s2","type":"text","x":96,"y":80,"w":600,"h":70,"text":"小标题","classes":["h3"]}]}
```"###;
        let (_, notice, changed) = apply_reply_ops(&mut d, 0, r);
        assert!(changed, "{notice:?}");
        assert!(d.slides[1].elements.iter().any(|e| e.classes == vec!["h3".to_string()]));
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));

        // 不存在的类仍然报错
        let bad = format!(
            "```json\n{{\"ops\":[{{\"op\":\"set_element\",\"id\":\"{tid}\",\"classes\":[\"h9\"]}}]}}\n```"
        );
        assert!(!apply_reply_ops(&mut d, 0, &bad).2);
    }

    #[test]
    fn outline_prompt_covers_cover_closing_and_title_style() {
        use crate::store::DEFAULT_OUTLINE_PROMPT as O;
        // 首页 / 尾页 / 章节页 / 独立 Slide 四级写法
        for k in [
            "首页（封面）",
            "# 主标题",
            "`kicker`",
            "> 副标题",
            "- 标签",
            "## 章节名",
            "章节页",
            "### 页标题",
            "独立 Slide",
            "尾页",
            "# THANKS",
            "> 感谢观看",
        ] {
            assert!(O.contains(k), "概要提示词缺：{k}");
        }
        // 主标题样式匹配：只有 `#` 是主标题（套主题 titleStyle），## / ### 都是纯色
        assert!(O.contains("主标题样式匹配"), "应有一节讲主标题样式匹配");
        assert!(O.contains("titleStyle"), "应点明样式来自主题 titleStyle");
        assert!(O.contains("渐变") && O.contains("纯色"), "应说明渐变/纯色两种情形");
        assert!(O.contains("不要在概要里写颜色 / 渐变 / 字号"), "不该让模型自己写样式");
        assert!(O.contains("除首页/尾页外不要用 `#`"), "`#` 只能用于首页/尾页");
        // 内容多时：默认拆更多 Slide，不压缩不设字数上限（除非用户要求浓缩）
        assert!(O.contains("不要压缩、不要总结"), "内容多时不该先压缩/总结");
        assert!(O.contains("更多 `###` 独立 Slide"), "应优先拆成更多 Slide");
        assert!(O.contains("只有用户明确要求「精简 / 浓缩 / 控制在 N 页」时"), "压缩只在用户要求时做");
        assert!(!O.contains("每条尽量不超过 20 字"), "不应再规定字数上限");
        assert!(!O.contains("每页 3–5 条要点"), "不应再限制每页要点条数");
        // 主题上下文里也点明 `#` 主标题会自动套 titleStyle（两处口径一致）
        let deck = model::new_deck();
        let ctx = crate::build_outline_context(&deck, "jbf-dark", O, "# T\n");
        assert!(ctx.contains("首页 / 尾页："), "主题上下文应带首页/尾页规范");
        assert!(ctx.contains("`#` 主标题自动套此 titleStyle"), "主题上下文应点明 # 与 titleStyle 的绑定");
        assert!(ctx.contains("grad=文字渐变 / solid=纯色"), "应解释 grad/solid 的含义");
    }

    #[test]
    fn deck_prompt_defers_to_theme_design() {
        use crate::build_chat_context;
        use crate::store::DEFAULT_DECK_PROMPT as P;
        // 1) 明确写「主题优先、本提示词只是兜底」
        assert!(P.contains("【优先级】"), "提示词应显式给出优先级");
        assert!(P.contains("以主题为准"), "冲突时应以主题为准");
        assert!(P.contains("主题没规定时的通用兜底"), "本提示词只做兜底");
        // 2) 不再写死与主题规范冲突的硬指标（旧版是 96px 边距 / 24–28px 正文）
        assert!(!P.contains("96px 页边距"), "旧提示词的 96px 边距与主题 spacing（60/64px）冲突");
        assert!(!P.contains("24–28px"), "旧提示词的正文 24–28px 与主题正文字号（18px）冲突");
        assert!(!P.contains("40–64px"), "标题梯度应与主题一致（h1 = 40/44px）");
        // 3) 关键约束还得在兜底里说清
        for k in ["留白优先", "不写死十六进制", "areaMax", "action / foldable / states / step", "themes.all.json"] {
            assert!(P.contains(k), "提示词缺关键兜底：{k}");
        }
        // 4) 主题段也声明优先级 → 两段口径一致
        let deck = model::new_deck();
        let ctx = build_chat_context(&deck, 0, &[], P, "jbf-blue");
        let t_at = ctx.find("系统级硬约束，优先级最高").expect("主题段的优先级声明");
        let p_at = ctx.find("以主题为准").expect("提示词的优先级声明");
        assert!(t_at < p_at, "主题约束排在通用提示词之前（两处口径一致）");
    }

    #[test]
    fn theme_context_lands_in_system_message_above_user() {
        use crate::store as st;
        use crate::{build_chat_context, build_messages};
        let deck = model::new_deck();
        let mut cfg = st::AiConfig::default();
        cfg.system_prompt = "你是助手".into();
        let ctx = build_chat_context(&deck, 0, &[], &cfg.deck_prompt, "jbf-blue");
        let history: Vec<(String, String)> =
            vec![("user".into(), "把标题改成红色 #FF0000，字号 60px".into())];
        let msgs = build_messages(&cfg, Some(&ctx), &history);

        // ① 第一条是 system，主题约束在里面，且在提示词与 Schema 之前
        assert_eq!(msgs[0]["role"], "system");
        let sys = msgs[0]["content"].as_str().unwrap();
        let th = sys.find("【当前主题：jbf-blue（科技蓝白）").expect("system 里必须有当前主题");
        let pr = sys.find("【工程美化提示词").expect("system 里应有工程提示词");
        assert!(th < pr, "主题约束必须排在用户/工程提示词之前");
        // 主题的 design 约束与令牌都在 system 里（不是被截断或丢在 history 后面）
        for k in ["── 设计原则 ──", "── 配色原则 ──", "── PPT 设计规范 ──", "--bg:#FFFFFF", "areaMax", "系统级硬约束，优先级最高"] {
            assert!(sys.contains(k), "system 缺少主题内容：{k}");
        }
        assert!(sys.contains("你是助手"), "system_prompt 仍在最前");

        // ② 用户消息是单独的 user 角色、排在 system 之后（优先级低于 system 里的主题硬约束）
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1]["role"], "user");
        assert!(msgs[1]["content"].as_str().unwrap().contains("#FF0000"));
        // ③ 主题段不会被 CHAT_CONTEXT_MAX_CHARS 截断：它在最前，且长度远小于上限
        assert!(th < 2_000, "主题段应在上下文最前面（实际偏移 {th}）");

        // ④ 概要阶段同样带主题
        let octx = crate::build_outline_context(&deck, "jbf-dark", "润色", "# T\n");
        let omsgs = build_messages(&cfg, Some(&octx), &history);
        assert!(omsgs[0]["content"].as_str().unwrap().contains("【当前主题：jbf-dark（科技深蓝）"));
    }

    #[test]
    fn chat_suggestions_are_stage_specific() {
        use crate::{DECK_SUGGESTIONS, OUTLINE_SUGGESTIONS};
        // 两阶段都给满 5 条、互不重复
        assert_eq!(OUTLINE_SUGGESTIONS.len(), 5);
        assert_eq!(DECK_SUGGESTIONS.len(), 5);
        let mut all: Vec<&str> = OUTLINE_SUGGESTIONS.iter().chain(DECK_SUGGESTIONS.iter()).copied().collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 10, "两阶段的推荐词不该撞车：{all:?}");
        // 例子里的「优化和润色」在概要阶段，且两阶段内容确实不同（概要改结构、工程改样式）
        assert!(OUTLINE_SUGGESTIONS.contains(&"优化和润色"));
        assert!(OUTLINE_SUGGESTIONS.iter().any(|s| s.contains("尾页")));
        assert!(DECK_SUGGESTIONS.iter().any(|s| s.contains("主题")));
        assert!(DECK_SUGGESTIONS.iter().all(|s| !OUTLINE_SUGGESTIONS.contains(s)));
    }

    #[test]
    fn theme_context_carries_design_constraints() {
        use crate::theme_chat_context;
        let deck = model::new_deck();
        // 指定方案：设计原则 / 配色原则 / PPT 设计规范 / 禁用项都要带上，且令牌是解析后的值
        let c = theme_chat_context(&deck, "jbf-blue");
        assert!(c.starts_with("【当前主题：jbf-blue（科技蓝白）"), "开头应是当前主题 id+标签");
        assert!(c.contains("系统级硬约束，优先级最高"), "应显式声明主题约束优先级最高");
        assert!(c.contains("高于用户消息"), "应明确主题约束高于用户消息");
        assert!(c.contains("── 设计原则 ──") && c.contains("── 配色原则 ──") && c.contains("── PPT 设计规范 ──"));
        assert!(c.contains("禁用（硬约束）："), "应带禁用项");
        assert!(c.contains("--bg:#FFFFFF;"), "应带解析后的令牌值，实际：{c}");
        assert!(c.contains("--accent:#3660DE;"));
        assert!(c.contains("图表色板（按顺序取色）：#0A308F #3660DE"));
        assert!(c.contains("面积上限："), "应带面积上限");
        assert!(c.contains("可选主题：dark（暗色） / light（亮色） / jbf-blue（科技蓝白） / jbf-dark（科技深蓝）"));
        // 暗色：令牌 = deck 的 theme.colors（默认值来自 base.dark）
        let d = theme_chat_context(&deck, "dark");
        assert!(d.contains("【当前主题：dark（暗色）"));
        assert!(d.contains(&format!("--bg:{};", deck.theme.colors.bg)));
        assert!(d.contains("标题：") && d.contains("style=grad"));
        // 不存在的 id → 退回 dark，不 panic
        let bad = theme_chat_context(&deck, "nope");
        assert!(bad.starts_with("【当前主题：dark（暗色）"));
        // deck 自定义方案（无 design）也能带，且明确说明没有约束
        let mut d2 = model::new_deck();
        d2.theme.schemes.insert(
            "mine".into(),
            model::Scheme { label: "我的方案".into(), ..model::Scheme::default() },
        );
        let m = theme_chat_context(&d2, "mine");
        assert!(m.contains("【当前主题：mine（我的方案）"));
        assert!(m.contains("没有 design 约束"));
    }

    #[test]
    fn prompts_are_split_per_stage_and_ordered() {
        use crate::{build_chat_context, build_outline_context};
        // 概要上下文：概要提示词在最前，然后是机器协议，最后是当前概要
        let deck0 = model::new_deck();
        let ctx = build_outline_context(&deck0, "jbf-blue", "把标题改得更有力", "# T\n\n## A\n- x\n");
        let th0 = ctx.find("【当前主题：jbf-blue（科技蓝白）").expect("概要约上下文也要带主题");
        let p = ctx.find("把标题改得更有力").expect("应带概要提示词");
        let g = ctx.find("【概要改稿协议】").expect("应带机器协议");
        let c = ctx.find("【当前 PPT 概要（Markdown）】").expect("应带当前概要");
        assert!(th0 < p && p < g && g < c, "顺序应为 主题 → 提示词 → 协议 → 内容");
        // 空提示词就不出现那一段
        let ctx2 = build_outline_context(&deck0, "dark", "   ", "# T\n");
        assert!(!ctx2.contains("【概要设计提示词"));
        // 协议里必须写清首页（封面）/ 尾页 / 内容页三种写法（对照 reference 的首页与尾页）
        for k in [
            "**首页（封面）**",
            "`kicker`",
            "`> 副标题`",
            "`- 标签`",
            "**章节页（`## 章节名`）**",
            "**章节下的独立 Slide（`### 页标题`）**",
            "**尾页**",
            "# THANKS",
            "> 感谢观看",
            "closing 尾页",
            "**主标题样式匹配**",
            "titleStyle",
            "不要写颜色 / 渐变 / 字号",
            "**内容多时不压缩**",
        ] {
            assert!(ctx.contains(k), "概要协议缺写法说明：{k}");
        }

        // 工程上下文：工程提示词在最前，Schema 与 ops 协议在它后面
        let deck = model::new_deck();
        let cctx = build_chat_context(&deck, 0, &[], "少用特效，多留白", "dark");
        let th = cctx.find("【当前主题：dark（暗色）").expect("应带当前主题上下文");
        let p2 = cctx.find("少用特效，多留白").expect("应带工程提示词");
        let sch = cctx.find("【工程文件 JSON Schema").expect("应带 Schema");
        let ops = cctx.find("【改稿协议】").expect("应带 ops 协议");
        assert!(th < p2 && p2 < sch && sch < ops, "顺序应为 主题约束 → 提示词 → Schema → ops 协议");
        assert!(cctx.starts_with("【当前主题：dark（暗色）"), "主题约束必须排在上下文最前");
        // 两个阶段的提示词互不串味
        assert!(!ctx.contains("工程美化提示词"));
        assert!(!cctx.contains("概要设计提示词"));
    }

    #[test]
    fn ai_config_prompts_default_and_compat() {
        use crate::store::{AiConfig, DEFAULT_DECK_PROMPT, DEFAULT_OUTLINE_PROMPT};
        let d = AiConfig::default();
        assert_eq!(d.outline_prompt, DEFAULT_OUTLINE_PROMPT);
        assert_eq!(d.deck_prompt, DEFAULT_DECK_PROMPT);
        assert!(DEFAULT_OUTLINE_PROMPT.contains("Markdown 概要"));
        assert!(DEFAULT_DECK_PROMPT.contains("schema"));

        // 旧 config.json（没有这两个字段）也能读出来 → 落到默认值
        let old = r#"{"base_url":"http://x/v1","api_key":"k","model":"m","system_prompt":"s"}"#;
        let cfg: AiConfig = serde_json::from_str(old).unwrap();
        assert_eq!(cfg.outline_prompt, DEFAULT_OUTLINE_PROMPT);
        assert_eq!(cfg.deck_prompt, DEFAULT_DECK_PROMPT);
        // 新的两个字段能存能读
        let mut edited = AiConfig::default();
        edited.outline_prompt = "自定义概要提示词".into();
        edited.deck_prompt = "自定义工程提示词".into();
        let json = serde_json::to_string(&edited).unwrap();
        let back: AiConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.outline_prompt, "自定义概要提示词");
        assert_eq!(back.deck_prompt, "自定义工程提示词");
    }

    #[test]
    fn config_lives_in_the_project_dir() {
        use crate::store::config_path;
        let p = config_path();
        let s = p.to_string_lossy().to_string();
        // 不放在用户目录：默认就在工程目录下的 .hppt-ide/config.json
        if std::env::var("HPPT_CONFIG").map(|v| v.trim().is_empty()).unwrap_or(true) {
            assert!(s.contains(".hppt-ide/config.json"), "{s}");
            assert!(
                s.starts_with(env!("CARGO_MANIFEST_DIR")),
                "应在工程目录下：{s}"
            );
            let legacy = format!("{}/.hppt-ide", std::env::var("HOME").unwrap_or_default());
            assert!(!s.starts_with(&legacy), "不应落在用户目录：{s}");
        }
    }

    #[test]
    fn ctx_keeps_only_the_latest_element() {
        use crate::keep_only_ctx;
        let mut ctx: Vec<String> = Vec::new();
        // 第一次加入
        assert!(keep_only_ctx(&mut ctx, "s1-e1"));
        assert_eq!(ctx, vec!["s1-e1".to_string()]);
        // 再加另一个 → 旧的被清掉，只留最新
        assert!(keep_only_ctx(&mut ctx, "s2-e3"));
        assert_eq!(ctx, vec!["s2-e3".to_string()], "应只保留最新上下文");
        // 重复加入同一个 → 列表不变，算“没换”
        assert!(!keep_only_ctx(&mut ctx, "s2-e3"));
        assert_eq!(ctx, vec!["s2-e3".to_string()]);
        // 删除（点 Tag 上的 ×）
        ctx.clear();
        assert!(ctx.is_empty());
    }

    #[test]
    fn mask_secret_hides_the_middle() {
        use crate::store::mask_secret;
        // 头尾各 4 位，中间固定 8 个星号；原 Key 的中间部分不出现在结果里
        let k = "sk-b5b47f7932539782a293fc34320c71b7b2ef65bd4544027235132d03784174f2";
        let m = mask_secret(k);
        assert_eq!(m, "sk-b********74f2");
        assert!(!m.contains("b5b47f79"));
        assert!(!m.contains("2539782"));
        // 短串全打码；空 → 未设置
        assert_eq!(mask_secret("12345678"), "********");
        assert_eq!(mask_secret("1234"), "****");
        assert_eq!(mask_secret("   "), "未设置");
        assert_eq!(mask_secret(""), "未设置");
    }

    #[test]
    fn outline_reply_replaces_whole_markdown() {
        use crate::{apply_outline_reply, extract_markdown_block, outline_slug};
        let cur = "# 旧标题\n\n## 第一页\n- 旧要点\n";
        let reply = "我把它扩成三页了：\n```markdown\n# 新标题\n\n## 第一页\n- 要点 A\n\n## 第二页\n- 要点 B\n```\n需要的话继续。";
        let (shown, notice, new_md) = apply_outline_reply(cur, reply);
        let new_md = new_md.expect("应整篇替换");
        assert_eq!(crate::model::outline_heading_count(&new_md), 3);
        assert!(!shown.contains("```"), "代码块应被剥掉：{shown}");
        assert!(shown.contains("我把它扩成三页了"));
        assert!(notice.unwrap().contains("3 页"));
        // 从概要能直接生出 3 页工程
        assert_eq!(crate::model::slides_from_markdown(&new_md).len(), 3);

        // 没有代码块 → 不动概要
        let (_, notice2, md2) = apply_outline_reply(cur, "建议你把第二页精简一下。");
        assert!(md2.is_none());
        assert!(notice2.is_none());
        // 没标题的 markdown 块 → 不替换，给提示
        let (_, notice3, md3) = apply_outline_reply(cur, "```markdown\n就是一段话\n```");
        assert!(md3.is_none());
        assert!(notice3.unwrap().contains("没有"));
        // 给定 markdown 代码块→能抽出并能从里面去重
        let (body, cleaned) = extract_markdown_block("看这里：```md\n# A\n```\n完").unwrap();
        assert!(body.starts_with("# A"));
        assert!(!cleaned.contains("```"));
        // 文件名安全化
        assert_eq!(outline_slug("2024 年度 / 总结"), "2024_年度_总结");
        assert_eq!(outline_slug("   "), "outline");
    }

    #[test]
    fn versions_are_recorded() {
        // 软件版本来自 Cargo.toml，Schema 版本来自 deck.schema.json 根级 "version"，二者都必须是 x.y.z
        fn semver_ok(s: &str) -> bool {
            let parts: Vec<&str> = s.split('.').collect();
            parts.len() == 3
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        }
        assert!(
            semver_ok(crate::APP_VERSION),
            "APP_VERSION = {}",
            crate::APP_VERSION
        );
        let sv = crate::schema_version();
        assert!(semver_ok(sv), "schema version = {sv}");
        assert_eq!(
            crate::version_line(),
            format!("v{} · Schema v{}", crate::APP_VERSION, sv)
        );
    }

    // ───────────────────────── 图片（ops + 上下文） ─────────────────────────

    /// 造一份带 1 张图片（asset 表里有字节）的 deck
    fn deck_with_image_asset() -> Deck {
        let mut d = model::new_deck();
        d.assets.insert(
            "9f2c1a4b7d0e5f38".into(),
            std::sync::Arc::from(format!("data:image/png;base64,{}", "A".repeat(4_000_000))),
        );
        let cw = d.meta.w;
        let ch = d.meta.h;
        d.slides[1].add_image(
            "asset:9f2c1a4b7d0e5f38".into(),
            "架构图".into(),
            vec![1600.0, 900.0],
            cw,
            ch,
        );
        d
    }

    #[test]
    fn image_ops_only_reference_existing_assets() {
        let mut d = deck_with_image_asset();
        let img_id = d.slides[1]
            .elements
            .iter()
            .find(|e| matches!(e.props, model::Props::Image { .. }))
            .map(|e| e.id.clone())
            .unwrap();

        // 改图片属性：合法
        let ops = serde_json::json!([
            {"op":"set_element","id":img_id,"fit":"cover","radius":16,"alt":"新说明","pos":"50% 30%"}
        ]);
        let (_, notice, _) = crate::apply_reply_ops(&mut d, 1, &format!("```json\n{}\n```", serde_json::json!({"ops": ops})));
        let nt = notice.unwrap_or_default();
        assert!(!nt.contains("未应用"), "{nt}");
        let el = d.slides[1].elements.iter().find(|e| e.id == img_id).unwrap();
        match &el.props {
            model::Props::Image { fit, radius, alt, pos, .. } => {
                assert_eq!(fit, "cover");
                assert_eq!(*radius, 16.0);
                assert_eq!(alt, "新说明");
                assert_eq!(pos, "50% 30%");
            }
            _ => panic!("元素类型被改了"),
        }

        // 悬空 hash 被拒（进 skipped）
        let bad = serde_json::json!([{"op":"set_element","id":img_id,"src":"asset:0000000000000000"}]);
        let (_, notice, _) = crate::apply_reply_ops(&mut d, 1, &format!("```json\n{}\n```", serde_json::json!({"ops": bad})));
        let nt = notice.unwrap_or_default();
        assert!(nt.contains("未应用"), "{nt}");

        // 造 base64 / 写路径都不行
        for src in [
            "data:image/png;base64,QUJD",
            "assets/x.png",
            "https://example.com/a.png",
        ] {
            let bad = serde_json::json!([{"op":"set_element","id":img_id,"src":src}]);
            let (_, notice, _) = crate::apply_reply_ops(&mut d, 1, &format!("```json\n{}\n```", serde_json::json!({"ops": bad})));
            assert!(notice.is_some(), "src={src} 竟然被收下了");
        }

        // add_element type=image：引用存在的 hash → 成功；不存在的 → 被拒
        let ok_op = serde_json::json!([{"op":"add_element","slide":"s2","type":"image",
            "src":"asset:9f2c1a4b7d0e5f38","x":600,"y":200,"w":420,"h":280}]);
        let n_before = d.slides[1].elements.len();
        let (_, notice, _) = crate::apply_reply_ops(&mut d, 1, &format!("```json\n{}\n```", serde_json::json!({"ops": ok_op})));
        let nt2 = notice.unwrap_or_default();
        assert!(!nt2.contains("未应用"), "{nt2}");
        assert_eq!(d.slides[1].elements.len(), n_before + 1);
        let added = d.slides[1].elements.last().unwrap();
        match &added.props {
            model::Props::Image { src, .. } => assert_eq!(src, "asset:9f2c1a4b7d0e5f38"),
            _ => panic!("不是图片元素"),
        }

        let bad_op = serde_json::json!([{"op":"add_element","slide":"s2","type":"image",
            "src":"asset:ffffffffffffffff","x":0,"y":0,"w":100,"h":100}]);
        let n_now = d.slides[1].elements.len();
        let (_, notice, _) = crate::apply_reply_ops(&mut d, 1, &format!("```json\n{}\n```", serde_json::json!({"ops": bad_op})));
        assert!(notice.is_some());
        assert_eq!(d.slides[1].elements.len(), n_now, "悬空图片不该被加进去");
    }

    #[test]
    fn chat_context_never_leaks_base64() {
        let mut d = deck_with_image_asset();
        // 再把一张 data: 形态的图（Q3）挂在另一页 —— 这一路最容易漏
        let cw = d.meta.w;
        let ch = d.meta.h;
        d.slides[2].add_image(
            format!("data:image/png;base64,{}", "B".repeat(3_000_000)),
            "内联图".into(),
            vec![100.0, 100.0],
            cw,
            ch,
        );
        let ctx = crate::build_chat_context(&d, 1, &[], "", &d.default_scheme());
        assert!(ctx.len() < 200_000, "上下文 {} 字符（应该只有几 k）", ctx.len());
        assert!(
            !crate::contains_long_base64(&ctx),
            "上下文里出现了 base64 图片数据（会撞爆 160k 上限）"
        );
        // 图片元素还是要能看见：asset:<hash> + fit + nat
        assert!(ctx.contains("asset:9f2c1a4b7d0e5f38"), "引用丢了");
        assert!(ctx.contains("fit=contain") || ctx.contains("\"fit\":\"contain\""));
        // 【可用图片】段：只列 hash / 类型 / 大小
        assert!(ctx.contains("【") || ctx.contains("可用图片"), "没有可用图片段");
        assert!(ctx.contains("image/png"), "没有列出图片类型");
        // data: 形态的元素在上下文里被换成短标记
        assert!(ctx.contains("已从上下文剔除"), "data: 形态没有被替换成短标记");

        // build_messages 的兜底自检：哪怕上下文里真有 base64，也不会进 system 消息
        let cfg = crate::store::AiConfig::default();
        let blob = format!("前缀 data:image/png;base64,{}", "A".repeat(500));
        let msgs = crate::build_messages(&cfg, Some(&blob), &[]);
        let sys = msgs[0]["content"].as_str().unwrap_or("");
        assert!(!sys.contains("AAAAAAAAAA"), "兜底自检没拦住：{}", &sys[..200.min(sys.len())]);
        assert!(sys.contains("已剔除"), "{sys}");
        // 普通文本（含 schema 里那句 `base64,.+$` 示例）不该被误杀
        let msgs2 = crate::build_messages(&cfg, Some("schema: ^data:image/png;base64,.+$"), &[]);
        let sys2 = msgs2[0]["content"].as_str().unwrap_or("");
        assert!(sys2.contains("schema:"), "误杀了正常上下文");
    }

    #[test]
    fn crop_inset_value_parses_and_clears() {
        assert_eq!(crate::crop_inset_value("0 0 0 0"), Some(None));
        assert_eq!(crate::crop_inset_value(""), Some(None));
        assert_eq!(
            crate::crop_inset_value("0 10 0 10"),
            Some(Some("inset(0% 10% 0% 10%)".into()))
        );
        // 1 / 2 / 3 个数的 CSS 简写
        assert_eq!(crate::crop_inset_value("5"), Some(Some("inset(5% 5% 5% 5%)".into())));
        assert_eq!(
            crate::crop_inset_value("5, 10"),
            Some(Some("inset(5% 10% 5% 10%)".into()))
        );
        assert_eq!(
            crate::crop_inset_value("1 2 3"),
            Some(Some("inset(1% 2% 3% 2%)".into()))
        );
        // 非法：负数 / 超 45 / 非数字 / 太多
        assert_eq!(crate::crop_inset_value("-1 0 0 0"), None);
        assert_eq!(crate::crop_inset_value("50 0 0 0"), None);
        assert_eq!(crate::crop_inset_value("a b"), None);
        assert_eq!(crate::crop_inset_value("1 2 3 4 5"), None);
        // 裁剪写进 style.clip-path，值必须在样式白名单校验里过得了
        assert!(model::valid_style_key("clip-path"));
        assert!(model::valid_style_value("inset(0% 10% 0% 10%)"));
        // 回填
        assert_eq!(crate::crop_text_of_inset("inset(0% 10% 0% 12.5%)"), "0 10 0 12.5");
        assert_eq!(crate::crop_text_of_inset("circle(50%)"), "circle(50%)");
    }

    #[test]
    fn reload_url_must_be_ipc_compatible() {
        // 回归：③ 预览 → ② 工程 之后必须还能收到 IPC（select / frame）。
        // wry 0.57 用「页面 URL」当 IPC Request 的 URI，`file://` 会让 http::Uri 解析失败
        // → ipc_handler 永不触发 → 画布里拖不动、改不了大小。这里同时守两头：
        let u = crate::doc_url_for(2, "");
        assert!(u.starts_with("hppt://"), "重载 URL 必须走 hppt:// 自定义协议：{u}");
        assert!(
            wry::http::Request::builder().uri(&u).body(()).is_ok(),
            "http::Uri 认不了这个 URL，IPC 会静默失效：{u}"
        );
        assert!(
            wry::http::Request::builder()
                .uri(crate::doc_url_for(1, "#1"))
                .body(())
                .is_ok(),
            "带 #anchor 的也要能解析"
        );
        // 反向守卫：file:// 必须被 http::Uri 拒（不然这个坑会悄悄回来）
        assert!(
            wry::http::Request::builder()
                .uri("file:///tmp/hppt-ide-webview-1.html")
                .body(())
                .is_err(),
            "如果新版 wry/http 开始接受 file://，这段注释与实现可以重新评估"
        );
    }

    #[test]
    fn deleting_the_only_image_leaves_asset_prunable() {
        // 删掉元素 → assets 里的字节变成未引用 → prune_assets 能清掉（保存时不带死重量）
        let mut d = deck_with_image_asset();
        let before = d.assets.len();
        assert_eq!(before, 1);
        let id = d.slides[1]
            .elements
            .iter()
            .find(|e| matches!(e.props, model::Props::Image { .. }))
            .map(|e| e.id.clone())
            .unwrap();
        d.slides[1].elements.retain(|e| e.id != id);
        assert_eq!(crate::image::prune_assets(&mut d), 1);
        assert!(d.assets.is_empty());
        // 校验依旧通过（没有任何悬空引用）
        assert!(model::validate(&d).is_empty(), "{:?}", model::validate(&d));
    }
}
