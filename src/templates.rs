use askama::Template;

/// カレンダー表示用のデータ構造
#[derive(Template)]
#[template(path = "calendar.html")]
pub struct CalendarTemplate {
    pub year: i32,
    pub month: u32,
    pub prev_year: i32,
    pub prev_month: u32,
    pub next_year: i32,
    pub next_month: u32,
    pub days: Vec<DayCell>,
}

/// カレンダーの1日分のセル情報
pub struct DayCell {
    pub day: u32, // 0 for empty
    pub thumbnail: Option<String>,
}

/// 1日の写真リスト表示用のテンプレート構造体
#[derive(Template)]
#[template(path = "day.html")]
pub struct DayTemplate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub photos: Vec<String>,
}

#[derive(Template)]
#[template(path = "upload.html")]
pub struct UploadTemplate;
