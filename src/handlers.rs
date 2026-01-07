use axum::{
    extract::{Multipart, Path, State},
    response::{Html, IntoResponse, Redirect},
};
use chrono::{Datelike, Local, NaiveDate};
use askama::Template;
use std::sync::Arc;

use crate::error::AppError;
use crate::services;
use crate::templates::{CalendarTemplate, DayCell, DayTemplate, UploadTemplate};
use crate::AppState;

/// multipart/form-data 形式の画像アップロード処理を行います。
pub async fn upload_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Redirect, AppError> {
    let mut passphrase_input = None;
    let mut file_data_list = Vec::new();

    while let Some(field) = multipart.next_field().await? {
        let name = field.name().unwrap_or("").to_string();

        if name == "passphrase" {
            let val = field.text().await?;
            passphrase_input = Some(val);
        } else if name == "file" {
            let data = field.bytes().await?;
            if !data.is_empty() {
                file_data_list.push(data);
            }
        }
    }

    // パスフレーズチェック
    let authorized = if let Some(pass) = passphrase_input {
        pass == state.config.upload.passphrase
    } else {
        false
    };

    if !authorized {
        tracing::warn!("Unauthorized upload attempt: invalid or missing passphrase");
        return Ok(Redirect::to("/"));
    }

    let mut success_count = 0;
    let mut error_count = 0;

    for data in file_data_list {
        // NOTE: 画像処理は重い処理のため、ブロッキングタスクとして実行します。
        // 個別のファイルのエラーで全体を中断しないように Result をハンドルします。
        let result = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            services::process_and_save_image(&data)
        })
        .await;

        match result {
            Ok(Ok(_)) => {
                success_count += 1;
            }
            Ok(Err(e)) => {
                // 画像処理自体のエラー（フォーマット不正など）
                tracing::error!("Failed to process image: {:#}", e);
                error_count += 1;
            }
            Err(e) => {
                // Tokioタスクのエラー（パニックなど）
                tracing::error!("Task join error: {:#}", e);
                error_count += 1;
            }
        }
    }

    tracing::info!(
        "Upload finished. Success: {}, Error: {}",
        success_count,
        error_count
    );

    let now = Local::now();
    Ok(Redirect::to(&format!("/{}/{}", now.year(), now.month())))
}

/// ルートへのアクセスを現在の年月のカレンダーへリダイレクトします。
pub async fn html_index() -> Redirect {
    let now = Local::now();
    Redirect::to(&format!("/{}/{}", now.year(), now.month()))
}

/// 指定された年月のディレクトリを走査し、カレンダーをレンダリングします。
pub async fn html_calendar(Path((year, month)): Path<(i32, u32)>) -> Result<impl IntoResponse, AppError> {
    if month < 1 || month > 12 {
        return Ok(Redirect::to("/").into_response());
    }

    // NOTE: カレンダーの最初の日付計算
    let first_day = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());

    // NOTE: 前月と翌月の計算（ナビゲーション用）
    let prev_date = if month == 1 {
        NaiveDate::from_ymd_opt(year - 1, 12, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month - 1, 1).unwrap()
    };

    let next_date = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    };

    let weekday_offset = first_day.weekday().num_days_from_sunday();
    let days_in_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap()
    }.signed_duration_since(first_day).num_days() as u32;

    let mut days = Vec::new();

    // Empty cells for offset
    for _ in 0..weekday_offset {
        days.push(DayCell { day: 0, thumbnail: None });
    }

    // NOTE: 日付ごとのセル生成とサムネイル画像の探索
    for d in 1..=days_in_month {
        let mut thumbnail = None;
        let dir_path = format!("data/{}/{}/{}", year, month, d);
        if tokio::fs::try_exists(&dir_path).await.unwrap_or(false) {
            let mut entries = tokio::fs::read_dir(&dir_path).await?;
            // NOTE: ディレクトリ内の最初のWebP画像をサムネイルとして採用します。
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if let Some(ext) = path.extension() {
                    if ext == "webp" {
                        let path_str = path.to_string_lossy().replace("\\", "/");
                        thumbnail = Some(format!("/{}", path_str));
                        break;
                    }
                }
            }
        }

        days.push(DayCell { day: d, thumbnail });
    }

    // Padding for grid
    while days.len() % 7 != 0 {
        days.push(DayCell { day: 0, thumbnail: None });
    }

    let template = CalendarTemplate {
        year,
        month,
        prev_year: prev_date.year(),
        prev_month: prev_date.month(),
        next_year: next_date.year(),
        next_month: next_date.month(),
        days,
    };

    Ok(Html(template.render()?).into_response())
}

/// 指定された日の全ての写真を取得し、レンダリングします。
pub async fn html_day(Path((year, month, day)): Path<(i32, u32, u32)>) -> Result<impl IntoResponse, AppError> {
    let mut photos = Vec::new();
    let dir_path = format!("data/{}/{}/{}", year, month, day);

    // NOTE: ディレクトリが存在する場合のみファイルをスキャンします。
    if tokio::fs::try_exists(&dir_path).await.unwrap_or(false) {
        let mut entries = tokio::fs::read_dir(&dir_path).await?;
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if let Some(ext) = path.extension() {
                if ext == "webp" {
                    let path_str = path.to_string_lossy().replace("\\", "/");
                    photos.push(format!("/{}", path_str));
                }
            }
        }
    }

    // NOTE: ファイル名順（時系列順）にソートします
    photos.sort();

    let template = DayTemplate {
        year, month, day, photos
    };

    Ok(Html(template.render()?).into_response())
}

/// 画像アップロードフォームをレンダリングします。
pub async fn html_upload_form() -> Result<impl IntoResponse, AppError> {
    Ok(Html(UploadTemplate.render()?).into_response())
}
