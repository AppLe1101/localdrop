use base64::{engine::general_purpose::STANDARD as B64, Engine};
use image::{imageops::FilterType, DynamicImage, ImageFormat, ImageReader};
use std::{io::Cursor, io::Read, path::Path};

pub const MAX_IMG_SRC: u64 = 25 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_PREVIEW_B64: usize = 90_000;
const THUMB: u32 = 160;

pub fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

pub fn is_image_ext(e: &str) -> bool {
    matches!(e, "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
}

pub fn is_text_ext(e: &str) -> bool {
    matches!(
        e,
        "txt" | "md" | "log" | "json" | "csv" | "xml" | "yaml" | "yml" | "toml" | "ini" | "rs" | "js" | "ts"
            | "tsx" | "jsx" | "py" | "c" | "cpp" | "h" | "java" | "go" | "html" | "css" | "sh" | "sql" | "kt" | "swift"
    )
}

fn reader(bytes: &[u8]) -> Option<ImageReader<Cursor<&[u8]>>> {
    ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()
}

pub fn thumb_jpeg(bytes: &[u8], max_side: u32) -> Option<Vec<u8>> {
    let (w, h) = reader(bytes)?.into_dimensions().ok()?;
    if (w as u64) * (h as u64) > MAX_PIXELS {
        return None;
    }
    let img = reader(bytes)?.decode().ok()?;
    let img = img.resize(max_side, max_side, FilterType::Triangle);
    let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
    let mut out = Vec::new();
    rgb.write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg).ok()?;
    Some(out)
}

pub fn thumb_data_url(bytes: &[u8], max_side: u32) -> Option<String> {
    thumb_jpeg(bytes, max_side).map(|j| format!("data:image/jpeg;base64,{}", B64.encode(j)))
}

pub fn text_head(path: &Path, chars: usize) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let cap = (chars * 4).clamp(1024, 65_536);
    let mut buf = vec![0u8; cap];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.contains(&0) {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).chars().take(chars).collect())
}

pub fn make_preview(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let ext = ext_of(path);
    if is_image_ext(&ext) && meta.len() <= MAX_IMG_SRC {
        let bytes = std::fs::read(path).ok()?;
        let b = B64.encode(thumb_jpeg(&bytes, THUMB)?);
        return (b.len() <= MAX_PREVIEW_B64).then(|| format!("img:{b}"));
    }
    if is_text_ext(&ext) {
        return text_head(path, 600).map(|t| format!("txt:{t}"));
    }
    None
}

pub fn sanitize_preview(p: &str) -> Option<String> {
    if let Some(b) = p.strip_prefix("img:") {
        if b.len() > MAX_PREVIEW_B64 {
            return None;
        }
        let bytes = B64.decode(b).ok()?;
        return Some(format!("img:{}", B64.encode(thumb_jpeg(&bytes, THUMB)?)));
    }
    if let Some(t) = p.strip_prefix("txt:") {
        let clean: String = t.chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').take(600).collect();
        return Some(format!("txt:{clean}"));
    }
    None
}