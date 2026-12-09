#![windows_subsystem = "windows"]
use eframe::egui::{Context, Visuals};
use eframe::{Frame, egui};
use serde::Deserialize;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use std::{fs, thread};

struct App {
    status: Arc<Mutex<Result<Stats, String>>>,
    refresh_tx: mpsc::Sender<()>,
}
const MARGIN: f32 = 10.0;

use std::path::PathBuf;


impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut Frame) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .inner_margin(MARGIN)
                    .fill(egui::Color32::from_rgba_unmultiplied(0, 0, 0, 100)),
            )
            .show(ctx, |ui| {
                let text = {
                    let lock = self.status.lock().unwrap();
                    match &*lock {
                        Ok(stats) => print_stats(stats),
                        Err(e) => e.clone(),
                    }
                };

                let area = ui.interact(
                    ui.max_rect().expand(MARGIN),
                    ui.id().with("drag_area"),
                    egui::Sense::click_and_drag(),
                );

                if area.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                area.context_menu(|ui| {
                    if ui
                        .button(
                            egui::RichText::new("Закрити")
                                .color(egui::Color32::WHITE)
                                .size(20.0),
                        )
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui
                        .button(
                            egui::RichText::new("Оновити зараз")
                                .color(egui::Color32::WHITE)
                                .size(20.0),
                        )
                        .clicked()
                    {
                        let _ = self.refresh_tx.send(());
                        ui.close_menu()
                    }
                    if ui
                        .button(
                            egui::RichText::new("Копіювати")
                                .color(egui::Color32::WHITE)
                                .size(20.0),
                        )
                        .clicked()
                    {
                        ctx.copy_text(text.clone());
                        ui.close_menu();
                    }
                });

                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .color(egui::Color32::WHITE)
                            .size(20.0),
                    )
                    .selectable(false),
                );
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            });
    }
    fn clear_color(&self, _visuals: &Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }
}

const API_URL: &str = "https://sapi.memories-app.org/admin/telemetry";

fn fetch_stats(token: &str) -> Result<Stats, String> {
    let response = ureq::get(API_URL)
        .timeout(std::time::Duration::from_secs(10))
        .set("Authorization", &format!("Bearer {token}"))
        .call();

    match response {
        Ok(r) => r
            .into_json::<Stats>()
            .map_err(|e| format!("Помилка читання json: {e}")),
        Err(ureq::Error::Status(401, _)) => Err("Помилка доступу".to_string()),
        Err(ureq::Error::Status(403, _)) => Err("Не правильний запит".to_string()),
        Err(ureq::Error::Status(code, _)) => Err(format!("Помилка сервера: {code}")),
        Err(e) => Err(format!("Помилка мережі: {e}")),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    #[serde(rename = "uniqueClickersCount")]
    unique_clickers: u64,
    #[serde(rename = "totalClicksToday")]
    clicks_today: u64,
    #[serde(rename = "totalClicksAllTime")]
    total_clicks: u64,
    total_businesses: u64,
    total_processors: u64,
    coins_earned_today: u64,
    total_coins_earned: u64,
    #[serde(rename = "uniqueClickersCountDiff")]
    unique_clickers_diff: i64,
    #[serde(rename = "totalClicksTodayDiff")]
    clicks_today_diff: i64,
}

fn fmt_num(n: u64) -> String {
    let digits = n.to_string();                       // 1000000 -> "1000000"
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {       // enumerate дає пари (індекс, символ)
        if i > 0 && (digits.len() - i) % 3 == 0 {     // скільки цифр лишилось, включно з поточною
            out.push(' ');
        }
        out.push(ch);
    }
    out
}
fn fmt_signed(n: i64) -> String {
    let sign = if n >= 0 { "+" } else { "-" };
    format!("{sign}{}", fmt_num(n.unsigned_abs()))   // unsigned_abs() = модуль як u64
}

fn print_stats(stats: &Stats) -> String {
    format!(
        "Унікальних гравців: {} ({})\
        \nКліків сьогодні: {} ({})\
        \nКліків загалом: {}\
        \nКуплено бізнесів: {}\
        \nКуплено крафтарень: {}\
        \nЗароблено монет сьогодні: {}\
        \nЗароблено монет загалом: {}",
        fmt_num(stats.unique_clickers),
        fmt_signed(stats.unique_clickers_diff),
        fmt_num(stats.clicks_today),
        fmt_signed(stats.clicks_today_diff),
        fmt_num(stats.total_clicks),
        fmt_num(stats.total_businesses),
        fmt_num(stats.total_processors),
        fmt_num(stats.coins_earned_today),
        fmt_num(stats.total_coins_earned)
    )
}
fn config_path() -> Result<PathBuf, String> {
    let appdata = std::env::var("APPDATA").map_err(|_| "нема APPDATA".to_string())?;
    Ok(PathBuf::from(appdata).parent().unwrap()
        .join("Local")
        .join("StrawberryWidget")
        .join("token.txt"))
}
fn read_token() -> Result<String, String> {
    let text = fs::read_to_string(config_path()?)
        .map_err(|e| format!("Не вдалось прочитати файл {:?}: {}", config_path(), e))?;
    let token = text.trim().replace("\n", "");
    if token.is_empty() {
        return Err("файл порожній".to_string());
    }

    Ok(token.to_string())
}

fn main() -> eframe::Result<()> {
    let shared: Arc<Mutex<Result<Stats, String>>> =
        Arc::new(Mutex::new(Err(String::from("Заватаження "))));

    let for_thread = Arc::clone(&shared);
    let (tx, rx) = mpsc::channel::<()>();

    thread::spawn(move || {
        loop {

            let result = read_token().and_then(|t| fetch_stats(&t));

            *for_thread.lock().unwrap() = result;

            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let app = App {
        status: shared,
        refresh_tx: tx,
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([380.0, 180.0])
            .with_position([50.0, 50.0])
            .with_decorations(false)
            .with_window_level(egui::WindowLevel::AlwaysOnBottom)
            .with_resizable(false)
            .with_taskbar(false)
            .with_transparent(true),

        ..std::default::Default::default()
    };

    eframe::run_native(
        "Strawberry Status",
        options,
        Box::new(|_cc| Ok(Box::new(app))),
    )
}
