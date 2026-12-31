//! 图片元素的数据层：嗅探格式、读原始像素、把文件读进 `Deck.assets`、剪枝死条目。
//!
//! 刻意放在独立模块（而不是继续塞 `model.rs`）：这一层只依赖 `model` 的公开类型，
//! 反过来 `model` 只通过 `image_default_frame` / 字段定义参与，不产生循环知识。
//!
//! **图片不进磁盘目录**：字节以 `data:image/<mime>;base64,…` 直接存在工程文件的
//! `assets` 表里（内容哈希为键）。所以这里没有「资产目录」概念，也不需要加载期校验路径。

use crate::model::{self, Deck, Slide, IMG_MAX_ASSETS, IMG_MAX_BYTES};
use base64::Engine;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Arc;

/// 导入结果
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedImage {
    /// 可直接写进 `Props::Image.src` 的值：`asset:<hash16>`
    pub src: String,
    pub mime: String,
    /// 原始字节数（不是 base64 长度）
    pub bytes: u64,
    /// 原始像素（解析失败为 0）
    pub w: f32,
    pub h: f32,
    /// 命中去重（表里已有同哈希）
    pub reused: bool,
}

/// 按魔数嗅探图片格式，返回 `(扩展名, mime 子类型)`。纯函数，好单测。
///
/// 扩展名与内容不一致时由 [`import_image`] 报错（防「改名成 .png 的 SVG/HTML」绕过）。
pub fn sniff_image(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.len() < 8 {
        // SVG 可以是纯文本，短一点也算（但至少要能看出 `<svg`）
        if is_svg(bytes) {
            return Some(("svg", "svg+xml"));
        }
        return None;
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(("png", "png"));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(("jpg", "jpeg"));
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(("gif", "gif"));
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "webp"));
    }
    if bytes.starts_with(b"BM") {
        return Some(("bmp", "bmp"));
    }
    // AVIF：ftyp box，品牌含 avif / avis
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" {
            return Some(("avif", "avif"));
        }
    }
    if is_svg(bytes) {
        return Some(("svg", "svg+xml"));
    }
    None
}

fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(2048)];
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let t = text.trim_start();
    (t.starts_with("<svg") || t.starts_with("<?xml") || t.starts_with("<!--") || t.starts_with("<!doctype svg"))
        && text.contains("<svg")
}

/// SVG 的纵深防御：拒外部实体与脚本（`<img>` 沙箱本来就不跑脚本，这两条是额外一层）
pub fn svg_is_safe(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    !text.contains("<!entity") && !text.contains("<script")
}

/// 从字节里读原始像素 `(宽, 高)`。解析不出来返回 `None`（不报错，`nat` 留空即可）。
pub fn image_size(bytes: &[u8], ext: &str) -> Option<(f32, f32)> {
    match ext {
        "png" => png_size(bytes),
        "jpg" | "jpeg" => jpeg_size(bytes),
        "gif" => gif_size(bytes),
        "webp" => webp_size(bytes),
        "bmp" => bmp_size(bytes),
        "svg" => svg_size(bytes),
        "avif" => avif_size(bytes),
        _ => None,
    }
}

fn be16(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 2).map(|s| u16::from_be_bytes([s[0], s[1]]) as u32)
}
fn be32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}
fn le16(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u32)
}
fn le32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn png_size(b: &[u8]) -> Option<(f32, f32)> {
    if b.len() < 24 || &b[12..16] != b"IHDR" {
        return None;
    }
    let w = be32(b, 16)? as f32;
    let h = be32(b, 20)? as f32;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

fn jpeg_size(b: &[u8]) -> Option<(f32, f32)> {
    let mut i = 2usize;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        // SOF0/SOF1/SOF2/SOF3/SOF5../SOF15（排除 DHT 0xC4 / JPG 0xC8 / DAC 0xCC）
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = be16(b, i + 5)? as f32;
            let w = be16(b, i + 7)? as f32;
            return (w > 0.0 && h > 0.0).then_some((w, h));
        }
        if marker == 0xD9 || marker == 0xDA {
            break; // EOI / SOS 之后不再有 SOF
        }
        let len = be16(b, i + 2)? as usize;
        if len < 2 {
            break;
        }
        i += 2 + len;
    }
    None
}

fn gif_size(b: &[u8]) -> Option<(f32, f32)> {
    let w = le16(b, 6)? as f32;
    let h = le16(b, 8)? as f32;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

fn bmp_size(b: &[u8]) -> Option<(f32, f32)> {
    let w = le32(b, 18)? as i32 as f32;
    let h = le32(b, 22)? as i32 as f32;
    (w > 0.0 && h != 0.0).then_some((w, h.abs()))
}

fn webp_size(b: &[u8]) -> Option<(f32, f32)> {
    if b.len() < 30 {
        return None;
    }
    match &b[12..16] {
        b"VP8X" => {
            // 画布宽高 = 24 位 LE + 1，位于 chunk payload 的 4..7 / 7..10
            let w = 1.0 + (b[24] as f32 + ((b[25] as f32) * 256.0) + ((b[26] as f32) * 65536.0));
            let h = 1.0 + (b[27] as f32 + ((b[28] as f32) * 256.0) + ((b[29] as f32) * 65536.0));
            (w > 0.0 && h > 0.0).then_some((w, h))
        }
        b"VP8 " => {
            // 起始码 9D 01 2A 之后：14 位宽 + 14 位高（LE）
            let i = b.windows(3).position(|w| w == [0x9D, 0x01, 0x2A])?;
            let w = (le16(b, i + 3)? & 0x3FFF) as f32;
            let h = (le16(b, i + 5)? & 0x3FFF) as f32;
            (w > 0.0 && h > 0.0).then_some((w, h))
        }
        b"VP8L" => {
            // 0x2F 签名之后：14 位 (w-1) + 14 位 (h-1)，按位紧排（LE 读 4 字节）
            if b[20] != 0x2F {
                return None;
            }
            let bits = le32(b, 21)?;
            let w = (bits & 0x3FFF) as f32 + 1.0;
            let h = ((bits >> 14) & 0x3FFF) as f32 + 1.0;
            (w > 0.0 && h > 0.0).then_some((w, h))
        }
        _ => None,
    }
}

fn avif_size(b: &[u8]) -> Option<(f32, f32)> {
    // 扫 `ispe` box：4 字节 version/flags 之后是两个 u32 BE（w, h）
    let i = b.windows(4).position(|w| w == b"ispe")?;
    let w = be32(b, i + 8)? as f32;
    let h = be32(b, i + 12)? as f32;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

fn svg_size(b: &[u8]) -> Option<(f32, f32)> {
    let text = String::from_utf8_lossy(b);
    let lower = text.to_ascii_lowercase();
    // 1) 优先 viewBox="minx miny w h"
    if let Some(i) = lower.find("viewbox") {
        let rest = &text[i..];
        if let Some(q1) = rest.find(|c| c == '"' || c == '\'') {
            let quote = rest.as_bytes()[q1] as char;
            let after = &rest[q1 + 1..];
            if let Some(q2) = after.find(quote) {
                let nums: Vec<f32> = after[..q2]
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse::<f32>().ok())
                    .collect();
                if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                    return Some((nums[2], nums[3]));
                }
            }
        }
    }
    // 2) 退回 width="…" height="…"（只在 <svg …> 标签内找）
    let svg_start = lower.find("<svg")?;
    let svg_end = lower[svg_start..].find('>').map(|i| svg_start + i).unwrap_or(text.len());
    let tag = &text[svg_start..svg_end];
    let attr = |name: &str| -> Option<f32> {
        let idx = tag.to_ascii_lowercase().find(name)?;
        let rest = &tag[idx + name.len()..];
        let eq = rest.find('=')?;
        // name 与 '=' 之间不能夹东西（除空白）：防止把 width-x 当成 width
        if !rest[..eq].trim().is_empty() {
            return None;
        }
        let rest = rest[eq + 1..].trim_start();
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let inner = &rest[1..];
        let end = inner.find(quote)?;
        let val = inner[..end].trim();
        let num: String = val
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        num.parse::<f32>().ok()
    };
    let w = attr("width")?;
    let h = attr("height")?;
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// 内容哈希（sha256 前 16 位 hex）
pub fn content_hash(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let out = h.finalize();
    let mut s = String::with_capacity(16);
    for b in out.iter().take(8) {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// 把本机图片文件读进 `deck.assets`，返回可写进 `Props::Image.src` 的 `asset:<hash16>`。
///
/// 只读源文件，不往磁盘写任何东西（图片字节进工程 JSON）。
pub fn import_image(deck: &mut Deck, path: &Path) -> Result<ImportedImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
    import_bytes(deck, &bytes, path.file_name().and_then(|s| s.to_str()).unwrap_or("图片"))
}

/// 同 [`import_image`]，但直接给字节（剪贴板 / 单测用）。
pub fn import_bytes(deck: &mut Deck, bytes: &[u8], name: &str) -> Result<ImportedImage, String> {
    if bytes.is_empty() {
        return Err(format!("{name} 是空文件（0 字节）"));
    }
    if bytes.len() as u64 > IMG_MAX_BYTES {
        return Err(format!(
            "{name} 有 {:.1} MB，超过 {:.0} MB 上限，请先压缩或降采样",
            bytes.len() as f64 / 1024.0 / 1024.0,
            IMG_MAX_BYTES as f64 / 1024.0 / 1024.0
        ));
    }
    let Some((ext, mime)) = sniff_image(bytes) else {
        return Err(format!(
            "{name} 不是支持的图片格式（支持 png / jpg / gif / svg / webp / avif / bmp）"
        ));
    };
    // 扩展名与内容一致性（防改名绕过）
    if let Some(have) = Path::new(name).extension().and_then(|s| s.to_str()) {
        let have = have.to_ascii_lowercase();
        let ok = have == ext || (ext == "jpg" && have == "jpeg") || (ext == "jpeg" && have == "jpg");
        if !ok {
            return Err(format!(
                "扩展名是 .{have}，但内容是 {ext}（不给改名后的文件放行）"
            ));
        }
    }
    if ext == "svg" && !svg_is_safe(bytes) {
        return Err(format!("{name} 里含 <script> 或 <!ENTITY，已拒绝"));
    }
    let key = content_hash(bytes);
    let src = format!("asset:{key}");
    if let Some(existing) = deck.assets.get(&key) {
        let (w, h) = image_size(bytes, ext).unwrap_or((0.0, 0.0));
        return Ok(ImportedImage {
            src,
            mime: format!("image/{mime}"),
            bytes: existing.len() as u64,
            w,
            h,
            reused: true,
        });
    }
    if deck.assets.len() >= IMG_MAX_ASSETS {
        return Err(format!("工程里的图片已达 {IMG_MAX_ASSETS} 张上限"));
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let uri = Arc::<str>::from(format!("data:image/{mime};base64,{b64}"));
    let (w, h) = image_size(bytes, ext).unwrap_or((0.0, 0.0));
    let bytes_len = bytes.len() as u64;
    deck.assets.insert(key, uri);
    Ok(ImportedImage {
        src,
        mime: format!("image/{mime}"),
        bytes: bytes_len,
        w,
        h,
        reused: false,
    })
}

/// 删掉 `deck.assets` 里未被任何元素 `src` 引用的条目，返回删掉的条数。
///
/// 只认 `src: "asset:<key>"`；`data:` 形态不经表，天然不受影响。
/// **不修悬空引用** —— 那是 `validate()` 的错，要让用户看见。
pub fn prune_assets(deck: &mut Deck) -> usize {
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for s in &deck.slides {
        for el in &s.elements {
            if let model::Props::Image { src, .. } = &el.props {
                if let Some(key) = src.trim().strip_prefix("asset:") {
                    used.insert(key.to_string());
                }
            }
        }
    }
    let before = deck.assets.len();
    deck.assets.retain(|k, _| used.contains(k));
    before - deck.assets.len()
}

/// 单张图片的 base64 字节数估算（用于状态栏显示「共 X MB」）
pub fn assets_total_bytes(deck: &Deck) -> usize {
    deck.assets.iter().map(|(_, v)| v.len() * 3 / 4).sum()
}

/// 供 UI 显示：把 `asset:<hash>` 缩成可读的短标签
pub fn short_src(src: &str) -> String {
    let s = src.trim();
    if let Some(k) = s.strip_prefix("asset:") {
        return format!("asset:{}", &k[..k.len().min(8)]);
    }
    if s.starts_with("data:image/") {
        let mime = s
            .strip_prefix("data:image/")
            .and_then(|r| r.split(';').next())
            .unwrap_or("?");
        return format!("data:{mime}（内联 {:.1} KB）", s.len() as f64 / 1024.0);
    }
    s.chars().take(24).collect()
}

/// 便捷：给页面加一张图片（默认放在画布居中；第 n 张错开 16px）
pub fn add_image_to_slide(
    deck: &mut Deck,
    slide_index: usize,
    img: &ImportedImage,
) -> Option<String> {
    let (cw, ch) = (deck.meta.w, deck.meta.h);
    let nat: Vec<f32> = if img.w > 0.0 && img.h > 0.0 {
        vec![img.w, img.h]
    } else {
        Vec::new()
    };
    let slide: &mut Slide = deck.slides.get_mut(slide_index)?;
    let id = slide.add_image(img.src.clone(), String::new(), nat, cw, ch);
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        // 最小 PNG：签名 + IHDR（只给到高宽，够 `image_size` 用）
        let mut b = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        b.extend_from_slice(&13u32.to_be_bytes());
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0]);
        b
    }

    fn gif(w: u16, h: u16) -> Vec<u8> {
        let mut b = b"GIF89a".to_vec();
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&[0, 0, 0, 0, 0]);
        b
    }

    fn jpeg(w: u16, h: u16) -> Vec<u8> {
        // SOI + APP0 + SOF0
        let mut b = vec![0xFF, 0xD8];
        b.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00]); // APP0 空壳
        b.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&[3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
        b
    }

    #[test]
    fn sniff_and_size_for_common_formats() {
        assert_eq!(sniff_image(&png(16, 9)), Some(("png", "png")));
        assert_eq!(image_size(&png(1600, 900), "png"), Some((1600.0, 900.0)));
        assert_eq!(sniff_image(&gif(320, 240)), Some(("gif", "gif")));
        assert_eq!(image_size(&gif(320, 240), "gif"), Some((320.0, 240.0)));
        assert_eq!(sniff_image(&jpeg(800, 600)), Some(("jpg", "jpeg")));
        assert_eq!(image_size(&jpeg(800, 600), "jpg"), Some((800.0, 600.0)));
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 480"><rect width="10" height="10"/></svg>"#;
        assert_eq!(sniff_image(svg), Some(("svg", "svg+xml")));
        assert_eq!(image_size(svg, "svg"), Some((480.0, 480.0)));
        let svg2 = br#"<svg width="120" height="60"><rect/></svg>"#;
        assert_eq!(image_size(svg2, "svg"), Some((120.0, 60.0)));
        // 不是图片
        assert_eq!(sniff_image(b"hello world, not an image"), None);
        // 空文件
        assert_eq!(sniff_image(&[]), None);
    }

    fn bmp(w: i32, h: i32) -> Vec<u8> {
        let mut b = b"BM".to_vec();
        b.extend_from_slice(&[0u8; 16]); // 文件头后续字段填 0（宽在偏移 18、高在 22）
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&[0u8; 4]);
        b
    }

    fn avif(w: u32, h: u32) -> Vec<u8> {
        // 最小 ftyp(avif) + 一个 ispe box（4 字节 version/flags + 两个 u32 BE）
        let mut b = vec![0x00, 0x00, 0x00, 0x18];
        b.extend_from_slice(b"ftyp");
        b.extend_from_slice(b"avif");
        b.extend_from_slice(&[0u8; 8]);
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x14]);
        b.extend_from_slice(b"ispe");
        b.extend_from_slice(&[0u8; 4]);
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b
    }

    #[test]
    fn avif_and_bmp_are_supported() {
        assert_eq!(sniff_image(&avif(640, 480)), Some(("avif", "avif")));
        assert_eq!(image_size(&avif(640, 480), "avif"), Some((640.0, 480.0)));
        assert_eq!(sniff_image(&bmp(320, 200)), Some(("bmp", "bmp")));
        assert_eq!(image_size(&bmp(320, 200), "bmp"), Some((320.0, 200.0)));
        // 负高（top-down BMP）取绝对值
        assert_eq!(image_size(&bmp(320, -200), "bmp"), Some((320.0, 200.0)));
        // 白名单里都有
        assert!(crate::model::IMG_MIMES.contains(&"avif"));
        assert!(crate::model::IMG_MIMES.contains(&"bmp"));
    }

    #[test]
    fn import_rejects_masquerade_and_oversize_and_dedupes() {
        let mut deck = Deck::default();
        // 改名伪装：内容是 PNG，名字却是 .svg
        let err = import_bytes(&mut deck, &png(10, 10), "fake.svg").unwrap_err();
        assert!(err.contains("但内容是 png"), "err={err}");
        // 空文件
        assert!(import_bytes(&mut deck, &[], "empty.png").is_err());
        // 超限
        let big = vec![0u8; (IMG_MAX_BYTES + 1) as usize];
        assert!(import_bytes(&mut deck, &big, "big.png").unwrap_err().contains("上限"));
        // 正常导入 + 同内容去重
        let a = import_bytes(&mut deck, &png(1600, 900), "a.png").unwrap();
        assert!(!a.reused);
        assert_eq!(deck.assets.len(), 1);
        let b = import_bytes(&mut deck, &png(1600, 900), "b.png").unwrap();
        assert!(b.reused);
        assert_eq!(a.src, b.src);
        assert_eq!(deck.assets.len(), 1);
        assert!(a.src.starts_with("asset:"));
        assert_eq!((a.w, a.h), (1600.0, 900.0));
        // SVG 里的 <script> 被拒
        let bad_svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
        assert!(import_bytes(&mut deck, bad_svg, "x.svg").unwrap_err().contains("script"));
    }

    #[test]
    fn animated_svg_is_detected_and_inlined_safely() {
        let anim = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" width="10" height="10"><defs><linearGradient id="g1"><stop offset="0" stop-color="#fff"/></linearGradient></defs><rect width="10" height="10" fill="url(#g1)"><animate attributeName="x" values="0;5;0" dur="1s" repeatCount="indefinite"/></rect></svg>"##;
        let still = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff"/></svg>"##;
        assert!(svg_is_animated(anim));
        assert!(!svg_is_animated(still));

        // 内联：id 加前缀 + 引用同步 + 根属性按 fit 写
        let out = inline_svg(anim, "e-s1-x1-", "cover", "架构\"图").expect("应该能内联");
        assert!(out.contains("id=\"e-s1-x1-g1\""), "{out}");
        assert!(out.contains("url(#e-s1-x1-g1)"), "{out}");
        assert!(out.contains("preserveAspectRatio=\"xMidYMid slice\""), "{out}");
        assert!(out.contains("width=\"100%\"") && out.contains("height=\"100%\""), "{out}");
        assert!(out.contains("role=\"img\""), "{out}");
        assert!(out.contains("aria-label=\"架构&quot;图\""), "{out}");
        assert!(out.contains("repeatCount=\"indefinite\""), "动画节点不能在清洗时被改掉");
        // contain / fill 的映射
        assert!(inline_svg(anim, "p-", "contain", "")
            .unwrap()
            .contains("xMidYMid meet"));
        assert!(inline_svg(anim, "p-", "fill", "").unwrap().contains("preserveAspectRatio=\"none\""));

        // 不安全的一律不许内联（回退 <img>）
        for bad in [
            r##"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg"><foreignObject><body>x</body></foreignObject></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><rect/></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg"><image href="https://x/a.png"/></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg"><style>.slide{display:none}</style><rect/></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg"><a href="javascript:alert(1)"><rect/></a></svg>"##,
            r##"<svg xmlns="http://www.w3.org/2000/svg"><use xlink:href="http://evil/x.svg#a"/></svg>"##,
        ] {
            assert!(inline_svg(bad, "p-", "contain", "").is_none(), "竟然放过了：{bad}");
        }
    }

    #[test]
    fn data_uri_helpers_round_trip() {
        let uri = "data:image/svg+xml;base64,PHN2Zy8+"; // "<svg/>"
        assert_eq!(data_uri_mime(uri), Some("svg+xml"));
        assert_eq!(data_uri_text(uri).as_deref(), Some("<svg/>"));
        assert_eq!(data_uri_mime("data:image/png;base64,AAA"), Some("png"));
        assert!(data_uri_text("data:image/png;base64,AAA").is_none());
        assert!(data_uri_mime("nope").is_none());
    }

    #[test]
    fn prune_keeps_referenced_and_drops_dead_entries() {
        let mut deck = Deck::default();
        let a = import_bytes(&mut deck, &png(10, 10), "a.png").unwrap();
        let b = import_bytes(&mut deck, &png(20, 20), "b.png").unwrap();
        assert_eq!(deck.assets.len(), 2);
        deck.slides = vec![model::make_slide("content", "s1", "标题", "正文")];
        let id = deck.slides[0].add_image(a.src.clone(), String::new(), vec![10.0, 10.0], 1280.0, 720.0);
        assert!(id.starts_with("s1-"));
        assert_eq!(prune_assets(&mut deck), 1);
        assert!(deck.assets.contains_key(a.src.trim_start_matches("asset:")));
        assert!(!deck.assets.contains_key(b.src.trim_start_matches("asset:")));
    }

    #[test]
    fn default_frame_is_proportional_centered_and_never_upscales() {
        // 大图：等比缩到画布 60% 宽
        let f = model::image_default_frame(&[1600.0, 900.0], 1280.0, 720.0);
        assert!((f.w / f.h - 1600.0 / 900.0).abs() < 0.01);
        assert!(f.w <= 1280.0 * 0.6 + 1.0 && f.h <= 720.0 * 0.6 + 1.0);
        assert_eq!(f.x, (1280.0 - f.w) / 2.0);
        // 小图：不放大（1:1 像素），且短边不小于 120
        let g = model::image_default_frame(&[64.0, 32.0], 1280.0, 720.0);
        assert!(g.w >= 120.0);
        assert!((g.w / g.h - 2.0).abs() < 0.02);
        // nat 缺失：退回 640×360（16:9）
        let h = model::image_default_frame(&[], 1280.0, 720.0);
        assert!((h.w / h.h - 16.0 / 9.0).abs() < 0.02);
    }
}

// ───────────────────── 动画 SVG：内联进 DOM ─────────────────────
//
// WebKit 的坑：**`<img src="data:image/svg+xml,…">` 里的 SMIL 动画在「URL 加载的文档」里不跑**
// （实测：② 工程首屏是 `with_html` → about:blank，动画正常；③ 预览是 `load_url(hppt://…)`
// 加载的文档，`getCurrentTime()` 在走、rAF 正常 60fps，但画面不更新）。内联进 DOM 后两端都动。
// 代价是 SVG 里的脚本/外链会进到页面里 → 内联前必须清洗（见 `inline_svg`）。

/// `data:image/...;base64,...` → mime 子类型（`png` / `svg+xml` / …）
pub fn data_uri_mime(uri: &str) -> Option<&str> {
    let rest = uri.trim().strip_prefix("data:image/")?;
    let end = rest.find(';')?;
    Some(&rest[..end])
}

/// `data:image/...;base64,...` → 解码后的 UTF-8 文本（SVG 用）
pub fn data_uri_text(uri: &str) -> Option<String> {
    let s = uri.trim();
    if data_uri_mime(s)? != "svg+xml" {
        return None;
    }
    let b64 = s.split_once(";base64,")?.1;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    String::from_utf8(bytes).ok()
}

/// 这个 SVG 是不是「会动的」（SMIL 动画）—— 这类必须内联，否则 WebKit 里是静的
pub fn svg_is_animated(svg: &str) -> bool {
    ["<animate", "<set ", "<set>", "animateTransform", "animateMotion"]
        .iter()
        .any(|k| svg.contains(k))
}

/// HTML 属性值转义
fn esc_attr_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// 内联前的安全闸门：只放行「纯画图」的 SVG
///
/// 拒绝：`<script>` / `<foreignObject>` / `<iframe` / `<style`（会污染整页 CSS）/ 事件属性 `on*=`
/// / 任何 `javascript:` / 外链（`href="http`、`url(http`）/ `<!ENTITY`。
/// 过不了就返回 `false`（调用方回退成 `<img>`：不动的画法一样，安全）。
pub fn svg_inline_is_safe(svg: &str) -> bool {
    let low = svg.to_ascii_lowercase();
    for bad in [
        "<script",
        "<foreignobject",
        "<iframe",
        "<style",
        "<!entity",
        "javascript:",
        "url(http",
        "url(//",
        // 外链只看 href / src：`xmlns="http://www.w3.org/2000/svg"` 是必须的，不算外链
        "href=\"http",
        "href='http",
        "href=\"//",
        "href='//",
        "src=\"http",
        "src='http",
    ] {
        if low.contains(bad) {
            return false;
        }
    }
    // 事件属性：空白 + onxxx= （`onload=` / `onbegin=` 之类）
    let b = low.as_bytes();
    let mut i = 0usize;
    while let Some(p) = low[i..].find("on") {
        let at = i + p;
        let before_ok = at == 0 || matches!(b[at - 1], b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'');
        let mut j = at + 2;
        while j < b.len() && b[j].is_ascii_alphanumeric() {
            j += 1;
        }
        if before_ok && j > at + 2 {
            let mut k = j;
            while k < b.len() && (b[k] == b' ' || b[k] == b'\t') {
                k += 1;
            }
            if k < b.len() && b[k] == b'=' {
                return false;
            }
        }
        i = at + 2;
    }
    // 只能以 <svg 开头（前面允许 <?xml ...?> 与注释）
    let head = low.trim_start();
    head.starts_with("<svg") || head.starts_with("<?xml") || head.starts_with("<!--") || head.starts_with("<!doctype svg")
}

/// 给 SVG 内部的 id 与引用统一加前缀（同一个 SVG 插两次、或多个 SVG 撞 id 时会串色）
///
/// 处理：`id="x"` / `id='x'` / `url(#x)` / `href="#x"` / `href='#x'`（含 `xlink:href`）。
fn prefix_svg_refs(svg: &str, pfx: &str) -> String {
    const PREFIX_MARKERS: [(&str, usize, bool); 5] = [
        ("url(#", 5, false),      // 不需要边界
        ("id=\"", 4, true),
        ("id='", 4, true),
        ("href=\"#", 7, true),
        ("href='#", 7, true),
    ];
    let mut out = String::with_capacity(svg.len() + 256);
    let mut i = 0usize;
    while i < svg.len() {
        let rest = &svg[i..];
        let prev = svg[..i].chars().next_back();
        let prev_ok = matches!(
            prev,
            None | Some(' ' | '\t' | '\n' | '\r' | '<' | '"' | '\'')
        );
        let mut hit = false;
        for (pat, keep, need_boundary) in PREFIX_MARKERS {
            if rest.starts_with(pat) && (!need_boundary || prev_ok) {
                out.push_str(pat);
                out.push_str(pfx);
                i += keep;
                hit = true;
                break;
            }
        }
        if hit {
            continue;
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 在开标签里改/加一个属性值（`name="value"`）
fn set_svg_attr(tag: &str, name: &str, value: &str) -> String {
    let lower = tag.to_ascii_lowercase();
    if let Some(p) = lower.find(&format!("{name}=\"")) {
        let start = p + name.len() + 2;
        if let Some(end) = tag[start..].find('"') {
            let mut out = String::from(&tag[..start]);
            out.push_str(value);
            out.push_str(&tag[start + end..]);
            return out;
        }
    }
    // 没有就插在 `>` 前（自闭合的 `/>` 也算）
    let close = tag.rfind('>').unwrap_or(tag.len());
    let slash = tag[..close].ends_with('/');
    let at = if slash { close - 1 } else { close };
    format!("{} {}=\"{}\"{}", &tag[..at], name, value, &tag[at..])
}

/// 把 SVG 文本变成可安全内联的 HTML 片段；过不了安全闸门 → `None`
///
/// * `pfx` 用来隔离 id（建议 `e-{元素 id}-`）
/// * `fit` → `preserveAspectRatio`（contain→meet / cover→slice / fill→none）
/// * `alt` → `role="img" aria-label`（内联后没有 `<img>` 的 alt 了）
pub fn inline_svg(svg: &str, pfx: &str, fit: &str, alt: &str) -> Option<String> {
    if !svg_inline_is_safe(svg) {
        return None;
    }
    let body = prefix_svg_refs(svg, pfx);
    // 改根 <svg …> 开标签
    let open_at = body.to_ascii_lowercase().find("<svg")?;
    let close_rel = body[open_at..].find('>')?;
    let tag = &body[open_at..open_at + close_rel + 1];
    let par = match fit {
        "cover" => "xMidYMid slice",
        "fill" => "none",
        _ => "xMidYMid meet",
    };
    let mut new_tag = set_svg_attr(tag, "width", "100%");
    new_tag = set_svg_attr(&new_tag, "height", "100%");
    new_tag = set_svg_attr(&new_tag, "preserveAspectRatio", par);
    new_tag = set_svg_attr(&new_tag, "role", "img");
    new_tag = set_svg_attr(&new_tag, "aria-label", &esc_attr_html(alt));
    // 去掉根节点自带的 style（可能带 width/height 固定值），统一由 CSS 控制
    let mut out = String::with_capacity(body.len() + 64);
    out.push_str(&body[..open_at]);
    out.push_str(&new_tag);
    out.push_str(&body[open_at + close_rel + 1..]);
    Some(out)
}
