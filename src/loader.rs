use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
};

use eframe::egui;
use image::{DynamicImage, GenericImageView, ImageDecoder, ImageReader};
use walkdir::WalkDir;

use crate::{
    exif_reader,
    model::{PhotoRecord, Thumbnail},
};

pub enum LoaderMessage {
    Started(usize),
    Photo(Box<PhotoRecord>),
    Progress { current: usize, total: usize },
    Finished { loaded: usize, cancelled: bool },
}

pub struct LoaderHandle {
    pub receiver: Receiver<LoaderMessage>,
    pub cancel: Arc<AtomicBool>,
}

pub fn start(paths: Vec<PathBuf>, recursive: bool, context: egui::Context) -> LoaderHandle {
    let (sender, receiver) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let worker_cancel = Arc::clone(&cancel);

    thread::spawn(move || {
        let files = collect_photo_paths(paths, recursive);
        let total = files.len();
        let _ = sender.send(LoaderMessage::Started(total));
        context.request_repaint();

        let mut loaded = 0;
        for (index, path) in files.into_iter().enumerate() {
            if worker_cancel.load(Ordering::Relaxed) {
                break;
            }
            let record = load_photo(path);
            if sender.send(LoaderMessage::Photo(Box::new(record))).is_err() {
                return;
            }
            loaded += 1;
            let _ = sender.send(LoaderMessage::Progress {
                current: index + 1,
                total,
            });
            context.request_repaint();
        }

        let cancelled = worker_cancel.load(Ordering::Relaxed);
        let _ = sender.send(LoaderMessage::Finished { loaded, cancelled });
        context.request_repaint();
    });

    LoaderHandle { receiver, cancel }
}

pub fn collect_photo_paths(paths: Vec<PathBuf>, recursive: bool) -> Vec<PathBuf> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();

    for path in paths {
        if path.is_file() {
            push_if_photo(&mut result, &mut seen, path);
            continue;
        }
        if !path.is_dir() {
            continue;
        }

        let walker = if recursive {
            WalkDir::new(path)
        } else {
            WalkDir::new(path).max_depth(1)
        };

        for entry in walker.into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() {
                push_if_photo(&mut result, &mut seen, entry.into_path());
            }
        }
    }

    result.sort_by_key(|path| path.to_string_lossy().to_lowercase());
    result
}

fn push_if_photo(result: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, path: PathBuf) {
    if is_supported(&path) {
        let identity = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if seen.insert(identity) {
            result.push(path);
        }
    }
}

fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "webp"
            )
        })
}

/// 画像とEXIFの向き（Orientation）を読み込む。`image::open`は向きを反映しないため、
/// デコーダーから向きを取得して呼び出し側で適用する。
fn open_oriented(path: &Path) -> image::ImageResult<(DynamicImage, image::metadata::Orientation)> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder)?;
    Ok((image, orientation))
}

fn swaps_axes(orientation: image::metadata::Orientation) -> bool {
    use image::metadata::Orientation::*;
    matches!(orientation, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
}

fn load_photo(path: PathBuf) -> PhotoRecord {
    let metadata = fs::metadata(&path).ok();
    let parsed = exif_reader::parse(&path);
    let (thumbnail, dimensions, image_warning) = match open_oriented(&path) {
        Ok((image, orientation)) => {
            // EXIFの向きを反映したサムネイルと画像サイズを作る。縮小後に回転するので、
            // 原寸画像を回転するより軽い。
            let mut small = image.thumbnail(192, 144);
            small.apply_orientation(orientation);
            let (width, height) = image.dimensions();
            let dimensions = Some(if swaps_axes(orientation) {
                (height, width)
            } else {
                (width, height)
            });
            let thumbnail = small.to_rgba8();
            let width = thumbnail.width() as usize;
            let height = thumbnail.height() as usize;
            (
                Some(Thumbnail {
                    width,
                    height,
                    rgba: thumbnail.into_raw(),
                }),
                dimensions,
                None,
            )
        }
        Err(error) => (None, None, Some(error.to_string())),
    };

    PhotoRecord {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        file_size: metadata.map_or(0, |value| value.len()),
        dimensions,
        taken_at: parsed.taken_at,
        camera: parsed.camera,
        gps: parsed.gps,
        exif: parsed.entries,
        thumbnail,
        warning: image_warning,
        path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extensions_are_case_insensitive() {
        assert!(is_supported(Path::new("a.JPG")));
        assert!(is_supported(Path::new("a.jpeg")));
        assert!(is_supported(Path::new("a.WebP")));
        assert!(!is_supported(Path::new("a.png")));
    }
}
