use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Thumbnail {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct ExifEntry {
    pub group: String,
    pub tag: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub enum GpsState {
    Available { latitude: f64, longitude: f64 },
    Missing,
    Error(String),
}

impl GpsState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Available { .. } => "GPSあり",
            Self::Missing => "GPSなし",
            Self::Error(_) => "エラー",
        }
    }

    pub fn coordinates(&self) -> Option<(f64, f64)> {
        match self {
            Self::Available {
                latitude,
                longitude,
            } => Some((*latitude, *longitude)),
            Self::Missing | Self::Error(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PhotoRecord {
    pub path: PathBuf,
    pub file_name: String,
    pub file_size: u64,
    pub dimensions: Option<(u32, u32)>,
    pub taken_at: Option<String>,
    pub camera: Option<String>,
    pub gps: GpsState,
    pub exif: Vec<ExifEntry>,
    pub thumbnail: Option<Thumbnail>,
    pub warning: Option<String>,
}
