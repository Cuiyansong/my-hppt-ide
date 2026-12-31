//! 无界面导出（基准测试 / 脚本用）：
//!   cargo run --bin hppt-export -- decks/bench.hppt.json out.html
//!
//! 和 GUI 的「导出」按钮走同一个 `render::export_document`。

#![allow(dead_code)]

#[path = "../model.rs"]
mod model;
#[path = "../image.rs"]
mod image;
#[path = "../render.rs"]
mod render;

// `--preview <deck> <out.html> [slideIndex]`：输出「预览壳」（页内编辑层），测试用
fn write_preview(src: &str, dst: &str, index: usize) -> ExitCode {
    let raw = match std::fs::read_to_string(src) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("读取 {src} 失败: {e}");
            return ExitCode::from(1);
        }
    };
    let deck: model::Deck = match serde_json::from_str(&raw) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("解析 {src} 失败: {e}");
            return ExitCode::from(1);
        }
    };
    let html = render::preview_shell(&deck, index);
    if let Err(e) = std::fs::write(dst, &html) {
        eprintln!("写入 {dst} 失败: {e}");
        return ExitCode::from(1);
    }
    println!("预览壳（第 {} 页）→ {}（{} KB）", index + 1, dst, html.len() / 1024);
    ExitCode::SUCCESS
}

use std::process::ExitCode;

fn main() -> ExitCode {
    // `--scheme <id>`：强制导出的外观方案（缺省 = 工程的默认方案 `theme.mode`），
    // 和 GUI 里「正在查看的方案」对应的那份 HTML 一致。可放在任意位置。
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    let mut scheme: Option<String> = None;
    // `--no-validate`：**仅供测试用** —— 跳过 validate 直接渲染，
    // 用来验证「坏数据也渲染成占位框而不是崩/空白」（例如悬空 asset 引用、超预算图）。
    let mut no_validate = false;
    let mut i = 0;
    while i < argv.len() {
        if argv[i] == "--scheme" && i + 1 < argv.len() {
            scheme = Some(argv[i + 1].clone());
            argv.drain(i..i + 2);
        } else if let Some(v) = argv[i].strip_prefix("--scheme=") {
            scheme = Some(v.to_string());
            argv.remove(i);
        } else if argv[i] == "--no-validate" {
            no_validate = true;
            argv.remove(i);
        } else {
            i += 1;
        }
    }
    let args = argv;
    // 有 --scheme 时用指定方案，并且不读 localStorage（否则会被上次放映的选择顶掉）
    let render_html = |deck: &model::Deck| -> String {
        match &scheme {
            Some(id) => render::export_document_with_scheme(deck, id, false),
            None => render::export_document(deck),
        }
    };
    // `--ratio 4:3 <deck> <out>`：导出前换画布比例（内容等比缩到装得下）
    if args.first().map(|a| a == "--ratio").unwrap_or(false) && args.len() >= 4 {
        let (_, w, h) = match args[1].as_str() {
            "16:9" => model::RATIO_16_9,
            "4:3" => model::RATIO_4_3,
            other => {
                eprintln!("未知比例 {other}（支持 16:9 / 4:3）");
                return ExitCode::from(2);
            }
        };
        let src = &args[2];
        let dst = &args[3];
        let raw = match std::fs::read_to_string(src) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("读取 {src} 失败: {e}");
                return ExitCode::from(1);
            }
        };
        let mut deck: model::Deck = match serde_json::from_str(&raw) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("解析 {src} 失败: {e}");
                return ExitCode::from(1);
            }
        };
        deck.set_canvas(w, h);
        let html = render_html(&deck);
        if let Err(e) = std::fs::write(dst, &html) {
            eprintln!("写入 {dst} 失败: {e}");
            return ExitCode::from(1);
        }
        println!(
            "导出 {} 页（{}）→ {dst}（{} KB）",
            deck.slides.len(),
            deck.ratio_label(),
            html.len() / 1024
        );
        return ExitCode::SUCCESS;
    }
    if args.first().map(|a| a == "--preview").unwrap_or(false) && args.len() >= 3 {
        let index = args.get(3).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        return write_preview(&args[1], &args[2], index);
    }
    if args.len() < 2 {
        eprintln!("用法: hppt-export [--scheme <id>] <deck.json> <out.html>");
        return ExitCode::from(2);
    }
    let (src, dst) = (&args[0], &args[1]);

    let raw = match std::fs::read_to_string(src) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("读取 {src} 失败: {e}");
            return ExitCode::from(1);
        }
    };
    let deck: model::Deck = match serde_json::from_str(&raw) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("解析 {src} 失败: {e}");
            return ExitCode::from(1);
        }
    };

    let errs = if no_validate { Vec::new() } else { model::validate(&deck) };
    if !errs.is_empty() {
        eprintln!("校验未通过（{} 条）：", errs.len());
        for e in errs.iter().take(10) {
            eprintln!("  - {e}");
        }
        return ExitCode::from(1);
    }

    let html = render_html(&deck);
    if let Err(e) = std::fs::write(dst, &html) {
        eprintln!("写入 {dst} 失败: {e}");
        return ExitCode::from(1);
    }
    println!(
        "导出 {} 页 → {}（{} KB）",
        deck.slides.len(),
        dst,
        html.len() / 1024
    );
    ExitCode::SUCCESS
}
