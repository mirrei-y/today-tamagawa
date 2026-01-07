use anyhow::{Context, Result};
use chrono::{Datelike, Local, NaiveDateTime, Timelike};
use std::io::Cursor;

/// 画像データを処理し、Exif情報に基づいてファイルシステムに保存します。
pub fn process_and_save_image(data: &[u8]) -> Result<()> {
    let img = image::load_from_memory(data).context("Failed to load image")?;
    let img = img.resize(2000, 2000, image::imageops::FilterType::Nearest);

    // NOTE: Exif情報の抽出
    let mut date = Local::now().naive_local();

    let mut reader = Cursor::new(data);
    let exif_reader = exif::Reader::new();

    if let Ok(exif) = exif_reader.read_from_container(&mut reader) {
        if let Some(field) = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY) {
            if let exif::Value::Ascii(ref vec) = field.value {
                if !vec.is_empty() {
                    if let Ok(s) = std::str::from_utf8(&vec[0]) {
                        // Exif format: "YYYY:MM:DD HH:MM:SS"
                        if let Ok(exif_date) = NaiveDateTime::parse_from_str(s, "%Y:%m:%d %H:%M:%S") {
                            date = exif_date;
                        }
                    }
                }
            }
        }
    }

    // NOTE: 保存先のディレクトリパスとファイル名を生成
    let year = date.year();
    let month = date.month();
    let day = date.day();
    let h = date.hour();
    let m = date.minute();
    let s = date.second();
    let dir_path = format!("data/{}/{}/{}", year, month, day);
    std::fs::create_dir_all(&dir_path)?;
    let file_name = format!("{:02}-{:02}-{:02}.webp", h, m, s);
    let file_path = std::path::Path::new(&dir_path).join(file_name);

    // NOTE: WebP形式でエンコードして保存
    let encoder = webp::Encoder::from_image(&img).map_err(|e| anyhow::anyhow!("Failed to create webp encoder: {:?}", e))?;
    let webp_data = encoder.encode(75f32);

    std::fs::write(file_path, &*webp_data)?;

    Ok(())
}
