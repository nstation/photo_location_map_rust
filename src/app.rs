use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
};

use eframe::egui::{self, Color32, RichText, TextureHandle, Vec2};
use rfd::FileDialog;
use walkers::{HttpTiles, Map, MapMemory, lon_lat, sources::OpenStreetMap};

use crate::{
    loader::{self, LoaderHandle, LoaderMessage},
    model::{GpsState, PhotoRecord, Thumbnail},
};

const DEFAULT_LATITUDE: f64 = 35.681236;
const DEFAULT_LONGITUDE: f64 = 139.767125;
const THUMBNAIL_SIZE: Vec2 = Vec2::new(96.0, 72.0);
const ROW_MARGIN: f32 = 6.0;
/// 一覧の1行の高さ。表示範囲の行だけを描くため、全行を同じ高さに固定する。
const ROW_HEIGHT: f32 = 72.0 + ROW_MARGIN * 2.0;

pub struct PhotoLocationMapApp {
    photos: Vec<PhotoRecord>,
    selected: Option<usize>,
    filter: String,
    recursive: bool,
    loader: Option<LoaderHandle>,
    progress: Option<(usize, usize)>,
    status: String,
    show_exif: bool,
    textures: HashMap<PathBuf, TextureHandle>,
    tiles: HttpTiles,
    map_memory: MapMemory,
}

impl PhotoLocationMapApp {
    pub fn new(context: &egui::Context) -> Self {
        install_japanese_font(context);
        let mut map_memory = MapMemory::default();
        let _ = map_memory.set_zoom(5.0);
        Self {
            photos: Vec::new(),
            selected: None,
            filter: String::new(),
            recursive: true,
            loader: None,
            progress: None,
            status: "写真を選択してください".to_owned(),
            show_exif: false,
            textures: HashMap::new(),
            tiles: HttpTiles::new(OpenStreetMap, context.clone()),
            map_memory,
        }
    }

    fn begin_load(&mut self, paths: Vec<PathBuf>, context: &egui::Context) {
        if paths.is_empty() {
            return;
        }
        if let Some(loader) = &self.loader {
            loader.cancel.store(true, Ordering::Relaxed);
        }
        self.photos.clear();
        self.textures.clear();
        self.selected = None;
        self.show_exif = false;
        self.progress = Some((0, 0));
        self.status = "写真を検索しています…".to_owned();
        self.loader = Some(loader::start(paths, self.recursive, context.clone()));
    }

    fn cancel_loading(&mut self) {
        if let Some(loader) = &self.loader {
            loader.cancel.store(true, Ordering::Relaxed);
            self.status = "中止しています…".to_owned();
        }
    }

    fn receive_loader_messages(&mut self) {
        let mut messages = Vec::new();
        if let Some(loader) = &self.loader {
            while let Ok(message) = loader.receiver.try_recv() {
                messages.push(message);
            }
        }

        for message in messages {
            match message {
                LoaderMessage::Started(total) => {
                    self.progress = Some((0, total));
                    self.status = if total == 0 {
                        "対応する写真が見つかりません".to_owned()
                    } else {
                        format!("{total}件の写真を読み込んでいます…")
                    };
                }
                LoaderMessage::Photo(photo) => self.photos.push(*photo),
                LoaderMessage::Progress { current, total } => {
                    self.progress = Some((current, total));
                }
                LoaderMessage::Finished { loaded, cancelled } => {
                    self.loader = None;
                    self.progress = None;
                    self.status = if cancelled {
                        format!("検索を中止しました（{loaded}件読み込み済み）")
                    } else if loaded == 0 {
                        "対応する写真が見つかりません".to_owned()
                    } else {
                        let gps_count = self
                            .photos
                            .iter()
                            .filter(|photo| photo.gps.coordinates().is_some())
                            .count();
                        format!("{loaded}件読み込み完了（GPSあり: {gps_count}件）")
                    };
                }
            }
        }
    }

    fn selected_photo(&self) -> Option<&PhotoRecord> {
        self.selected.and_then(|index| self.photos.get(index))
    }

    fn select(&mut self, index: usize) {
        if self.selected == Some(index) {
            self.show_exif = true;
            return;
        }
        self.selected = Some(index);
        if let Some((latitude, longitude)) = self.photos[index].gps.coordinates() {
            let position = lon_lat(longitude, latitude);
            self.map_memory.center_at(position);
            let _ = self.map_memory.set_zoom(14.0);
        }
    }

    fn texture_for(
        textures: &mut HashMap<PathBuf, TextureHandle>,
        context: &egui::Context,
        path: &Path,
        thumbnail: &Thumbnail,
    ) -> TextureHandle {
        textures
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [thumbnail.width, thumbnail.height],
                    &thumbnail.rgba,
                );
                context.load_texture(path.display().to_string(), image, Default::default())
            })
            .clone()
    }

    fn top_bar(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .exact_size(70.0)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("写真位置マップ").size(24.0));
                    ui.allocate_ui_with_layout(
                        ui.available_size(),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let loading = self.loader.is_some();
                            if ui
                                .add_enabled(loading, egui::Button::new("検索を中止"))
                                .clicked()
                            {
                                self.cancel_loading();
                            }
                            if ui.button("フォルダを開く").clicked()
                                && let Some(folder) = FileDialog::new().pick_folder()
                            {
                                self.begin_load(vec![folder], &ui.ctx().clone());
                            }
                            ui.checkbox(&mut self.recursive, "サブフォルダを検索");
                        },
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(&self.status);
                    if let Some((current, total)) = self.progress {
                        let fraction = if total == 0 {
                            0.0
                        } else {
                            current as f32 / total as f32
                        };
                        ui.add(
                            egui::ProgressBar::new(fraction)
                                .desired_width(240.0)
                                .text(format!("{current}/{total}")),
                        );
                    }
                });
            });
    }

    fn photo_list(&mut self, root: &mut egui::Ui, context: &egui::Context) {
        let hovering_files = context.input(|input| !input.raw.hovered_files.is_empty());
        egui::Panel::left("photo_list")
            .default_size(410.0)
            .min_size(320.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(if hovering_files {
                        Color32::from_rgb(220, 240, 255)
                    } else {
                        Color32::from_rgb(248, 250, 253)
                    })
                    .inner_margin(8.0),
            )
            .show(root, |ui| {
                if self.photos.is_empty() {
                    egui::Frame::new()
                        .fill(if hovering_files {
                            Color32::from_rgb(220, 240, 255)
                        } else {
                            Color32::from_rgb(245, 248, 252)
                        })
                        .stroke(egui::Stroke::new(
                            if hovering_files { 3.0 } else { 1.0 },
                            if hovering_files {
                                Color32::from_rgb(25, 110, 210)
                            } else {
                                Color32::from_rgb(145, 160, 180)
                            },
                        ))
                        .corner_radius(6.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.set_min_size(ui.available_size());
                            ui.centered_and_justified(|ui| {
                                ui.vertical_centered(|ui| {
                                    ui.heading(if hovering_files {
                                        "ここにドロップ"
                                    } else {
                                        "写真一覧"
                                    });
                                    ui.label(
                                        RichText::new(if self.loader.is_some() {
                                            "写真を読み込んでいます…"
                                        } else if hovering_files {
                                            "ドロップして読み込む"
                                        } else {
                                            "写真またはフォルダをドラッグ＆ドロップ"
                                        })
                                        .strong()
                                        .color(
                                            if hovering_files {
                                                Color32::from_rgb(20, 90, 180)
                                            } else {
                                                Color32::DARK_GRAY
                                            },
                                        ),
                                    );
                                    ui.small("JPEG・WebP対応");
                                });
                            });
                        });
                    return;
                }

                egui::Frame::new()
                    .fill(if hovering_files {
                        Color32::from_rgb(220, 240, 255)
                    } else {
                        Color32::from_rgb(245, 248, 252)
                    })
                    .stroke(egui::Stroke::new(
                        if hovering_files { 2.0 } else { 1.0 },
                        if hovering_files {
                            Color32::from_rgb(25, 110, 210)
                        } else {
                            Color32::from_rgb(145, 160, 180)
                        },
                    ))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.heading(format!("写真一覧 ({})", self.photos.len()));
                            ui.allocate_ui_with_layout(
                                ui.available_size(),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_enabled(
                                            self.selected.is_some(),
                                            egui::Button::new("EXIF情報を表示"),
                                        )
                                        .clicked()
                                    {
                                        self.show_exif = true;
                                    }
                                },
                            );
                        });
                        ui.small(if hovering_files {
                            "ここにドロップして読み込む"
                        } else {
                            "写真・フォルダはいつでもドラッグ＆ドロップできます"
                        });
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text("ファイル名・撮影日時で絞り込み"),
                );
                ui.separator();

                let filter = self.filter.to_lowercase();
                let visible: Vec<usize> = self
                    .photos
                    .iter()
                    .enumerate()
                    .filter_map(|(index, photo)| {
                        let searchable = format!(
                            "{} {}",
                            photo.file_name,
                            photo.taken_at.as_deref().unwrap_or_default()
                        )
                        .to_lowercase();
                        (filter.is_empty() || searchable.contains(&filter)).then_some(index)
                    })
                    .collect();

                // 写真が多くても重くならないよう、表示範囲の行だけを描く。
                // 写真データ（サムネイルやEXIF）は複製せず参照する。
                let photos = &self.photos;
                let textures = &mut self.textures;
                let selected_index = self.selected;
                let mut clicked = None;
                egui::ScrollArea::vertical().show_rows(
                    ui,
                    ROW_HEIGHT,
                    visible.len(),
                    |ui, range| {
                        for &index in &visible[range] {
                            let photo = &photos[index];
                            let selected = selected_index == Some(index);
                            let frame = egui::Frame::new()
                                .fill(if selected {
                                    Color32::from_rgb(220, 235, 255)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .corner_radius(6.0)
                                .inner_margin(ROW_MARGIN);

                            let response = frame
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.set_height(THUMBNAIL_SIZE.y);
                                    ui.horizontal(|ui| {
                                        if let Some(thumbnail) = &photo.thumbnail {
                                            let texture = Self::texture_for(
                                                textures,
                                                context,
                                                &photo.path,
                                                thumbnail,
                                            );
                                            ui.add(
                                                egui::Image::new(&texture)
                                                    .fit_to_exact_size(THUMBNAIL_SIZE),
                                            );
                                        } else {
                                            ui.allocate_ui(THUMBNAIL_SIZE, |ui| {
                                                ui.centered_and_justified(|ui| {
                                                    ui.label("画像なし");
                                                });
                                            });
                                        }
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&photo.file_name).strong());
                                            ui.label(
                                                photo
                                                    .taken_at
                                                    .as_deref()
                                                    .unwrap_or("撮影日時なし"),
                                            );
                                            let color = match photo.gps {
                                                GpsState::Available { .. } => Color32::DARK_GREEN,
                                                GpsState::Missing => Color32::GRAY,
                                                GpsState::Error(_) => Color32::DARK_RED,
                                            };
                                            ui.colored_label(color, photo.gps.label());
                                        });
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if response.clicked() {
                                clicked = Some(index);
                            }
                            // 行の高さを固定するため、区切り線は行間に描画だけ行う。
                            let rect = response.rect;
                            let y = rect.bottom() + ui.spacing().item_spacing.y / 2.0;
                            ui.painter().hline(
                                rect.x_range(),
                                y,
                                ui.visuals().widgets.noninteractive.bg_stroke,
                            );
                        }
                    },
                );
                if let Some(index) = clicked {
                    self.select(index);
                }
            });
    }

    fn map_panel(&mut self, root: &mut egui::Ui) {
        egui::CentralPanel::default().show(root, |ui| {
            // 地図表示に必要な項目だけを取り出し、サムネイルやEXIFは複製しない。
            let selected = self
                .selected_photo()
                .map(|photo| (photo.file_name.clone(), photo.gps.clone()));
            if let Some((file_name, gps)) = selected {
                ui.horizontal(|ui| {
                    ui.heading(&file_name);
                    if let Some((latitude, longitude)) = gps.coordinates() {
                        ui.label(format!("{latitude:.6}, {longitude:.6}"));
                        ui.allocate_ui_with_layout(
                            ui.available_size(),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Googleマップで開く").clicked() {
                                    let url = format!(
                                        "https://www.google.com/maps/search/?api=1&query={latitude},{longitude}"
                                    );
                                    if let Err(error) = open::that(url) {
                                        self.status =
                                            format!("ブラウザを開けませんでした: {error}");
                                    }
                                }
                            }
                        );
                    }
                });
                if let Some((latitude, longitude)) = gps.coordinates() {
                    let position = lon_lat(longitude, latitude);
                    Map::new(Some(&mut self.tiles), &mut self.map_memory, position)
                        .zoom_with_ctrl(false)
                        .show(ui, |ui, _response, projector, _memory| {
                            let point = projector.project(position);
                            let point = egui::pos2(point.x, point.y);
                            ui.painter().circle_filled(point, 9.0, Color32::RED);
                            ui.painter().circle_stroke(
                                point,
                                11.0,
                                egui::Stroke::new(2.0, Color32::WHITE),
                            );
                        });
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.heading("GPS情報がありません");
                            if let GpsState::Error(error) = &gps {
                                ui.colored_label(Color32::DARK_RED, error);
                            }
                        });
                    });
                }
            } else {
                let position = lon_lat(DEFAULT_LONGITUDE, DEFAULT_LATITUDE);
                Map::new(Some(&mut self.tiles), &mut self.map_memory, position)
                    .zoom_with_ctrl(false)
                    .show(ui, |ui, _response, _projector, _memory| {
                        egui::Frame::new()
                            .fill(Color32::from_white_alpha(220))
                            .corner_radius(6.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.label("写真を選択すると撮影位置を表示します");
                            });
                    });
            }
        });
    }

    fn exif_window(&mut self, context: &egui::Context) {
        if !self.show_exif {
            return;
        }
        let Some(index) = self.selected.filter(|&index| index < self.photos.len()) else {
            self.show_exif = false;
            return;
        };
        let photo = &self.photos[index];

        let close_requested = context.show_viewport_immediate(
            egui::ViewportId::from_hash_of("photo_exif_window"),
            egui::ViewportBuilder::default()
                .with_title(format!("EXIF情報 - {}", photo.file_name))
                .with_icon(crate::app_icon())
                .with_inner_size([760.0, 640.0])
                .with_min_inner_size([560.0, 420.0]),
            |ui, _viewport_class| {
                let close_requested = ui.input(|input| input.viewport().close_requested());
                egui::CentralPanel::default().show(ui, |ui| {
                    Self::exif_contents(ui, photo);
                });
                close_requested
            },
        );
        if close_requested {
            self.show_exif = false;
        }
    }

    fn exif_contents(ui: &mut egui::Ui, photo: &PhotoRecord) {
        ui.heading(&photo.file_name);
        ui.label(photo.path.display().to_string());
        ui.separator();
        egui::Grid::new("basic_info")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label("ファイルサイズ");
                ui.label(format_file_size(photo.file_size));
                ui.end_row();
                ui.label("画像サイズ");
                ui.label(
                    photo
                        .dimensions
                        .map(|(width, height)| format!("{width} × {height}"))
                        .unwrap_or_else(|| "不明".to_owned()),
                );
                ui.end_row();
                ui.label("撮影日時");
                ui.label(photo.taken_at.as_deref().unwrap_or("なし"));
                ui.end_row();
                ui.label("カメラ");
                ui.label(photo.camera.as_deref().unwrap_or("なし"));
                ui.end_row();
                ui.label("GPS");
                ui.label(match photo.gps.coordinates() {
                    Some((lat, lon)) => format!("{lat:.8}, {lon:.8}"),
                    None => photo.gps.label().to_owned(),
                });
                ui.end_row();
            });
        if let Some(warning) = &photo.warning {
            ui.colored_label(Color32::DARK_RED, warning);
        }
        ui.separator();
        ui.heading(format!("EXIFタグ ({})", photo.exif.len()));
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("exif_table")
                .num_columns(3)
                .striped(true)
                .min_col_width(120.0)
                .show(ui, |ui| {
                    ui.strong("グループ");
                    ui.strong("タグ");
                    ui.strong("値");
                    ui.end_row();
                    for entry in &photo.exif {
                        ui.label(&entry.group);
                        ui.label(&entry.tag);
                        ui.label(&entry.value);
                        ui.end_row();
                    }
                });
        });
    }

    fn handle_dropped_files(&mut self, context: &egui::Context) {
        let paths = context.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect::<Vec<_>>()
        });
        if !paths.is_empty() {
            self.begin_load(paths, context);
        }
    }
}

impl eframe::App for PhotoLocationMapApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.receive_loader_messages();
        self.handle_dropped_files(&context);
        self.top_bar(ui);
        self.photo_list(ui, &context);
        self.map_panel(ui);
        self.exif_window(&context);
    }
}

fn install_japanese_font(context: &egui::Context) {
    #[cfg(target_os = "windows")]
    let candidates = [
        r"C:\Windows\Fonts\YuGothM.ttc",
        r"C:\Windows\Fonts\meiryo.ttc",
        r"C:\Windows\Fonts\msgothic.ttc",
    ];
    #[cfg(target_os = "macos")]
    let candidates = [
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
        "/System/Library/Fonts/ヒラギノ丸ゴ ProN W4.ttc",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "",
    ];

    let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) else {
        return;
    };

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "system_japanese".to_owned(),
        egui::FontData::from_owned(bytes).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "system_japanese".to_owned());
    }
    context.set_fonts(fonts);
}

fn format_file_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} bytes")
    }
}
