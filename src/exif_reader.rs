use std::{fs::File, io::BufReader, path::Path};

use exif::{Exif, In, Reader, Tag, Value};

use crate::model::{ExifEntry, GpsState};

pub struct ParsedExif {
    pub taken_at: Option<String>,
    pub camera: Option<String>,
    pub gps: GpsState,
    pub entries: Vec<ExifEntry>,
}

pub fn parse(path: &Path) -> ParsedExif {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) => {
            return ParsedExif {
                taken_at: None,
                camera: None,
                gps: GpsState::Error(error.to_string()),
                entries: Vec::new(),
            };
        }
    };

    let mut reader = BufReader::new(file);
    let exif = match Reader::new().read_from_container(&mut reader) {
        Ok(exif) => exif,
        Err(exif::Error::NotFound(_)) => {
            return ParsedExif {
                taken_at: None,
                camera: None,
                gps: GpsState::Missing,
                entries: Vec::new(),
            };
        }
        Err(error) => {
            return ParsedExif {
                taken_at: None,
                camera: None,
                gps: GpsState::Error(error.to_string()),
                entries: Vec::new(),
            };
        }
    };

    let taken_at = field_text(&exif, Tag::DateTimeOriginal)
        .or_else(|| field_text(&exif, Tag::DateTimeDigitized))
        .or_else(|| field_text(&exif, Tag::DateTime));

    let make = field_text(&exif, Tag::Make);
    let model = field_text(&exif, Tag::Model);
    let camera = match (make, model) {
        (Some(make), Some(model)) if model.starts_with(&make) => Some(model),
        (Some(make), Some(model)) => Some(format!("{make} {model}")),
        (Some(make), None) => Some(make),
        (None, Some(model)) => Some(model),
        (None, None) => None,
    };

    let gps = parse_gps(&exif);
    let entries = exif
        .fields()
        .map(|field| ExifEntry {
            group: format!("{:?}", field.ifd_num),
            tag: format!("{:?}", field.tag),
            value: field.display_value().with_unit(&exif).to_string(),
        })
        .collect();

    ParsedExif {
        taken_at,
        camera,
        gps,
        entries,
    }
}

fn field_text(exif: &Exif, tag: Tag) -> Option<String> {
    let field = exif.get_field(tag, In::PRIMARY)?;
    let text = match &field.value {
        Value::Ascii(values) => values
            .first()
            .map(|bytes| String::from_utf8_lossy(bytes).trim().to_owned()),
        _ => Some(field.display_value().with_unit(exif).to_string()),
    }?;
    (!text.is_empty()).then_some(text)
}

fn parse_gps(exif: &Exif) -> GpsState {
    let latitude = coordinate(exif, Tag::GPSLatitude);
    let longitude = coordinate(exif, Tag::GPSLongitude);

    match (latitude, longitude) {
        (Some(mut latitude), Some(mut longitude)) => {
            if matches!(
                field_text(exif, Tag::GPSLatitudeRef).as_deref(),
                Some("S") | Some("s")
            ) {
                latitude = -latitude;
            }
            if matches!(
                field_text(exif, Tag::GPSLongitudeRef).as_deref(),
                Some("W") | Some("w")
            ) {
                longitude = -longitude;
            }
            if (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude) {
                GpsState::Available {
                    latitude,
                    longitude,
                }
            } else {
                GpsState::Error("GPS座標が範囲外です".to_owned())
            }
        }
        (None, None) => GpsState::Missing,
        _ => GpsState::Error("GPS緯度または経度が不足しています".to_owned()),
    }
}

fn coordinate(exif: &Exif, tag: Tag) -> Option<f64> {
    let field = exif.get_field(tag, In::PRIMARY)?;
    let Value::Rational(parts) = &field.value else {
        return None;
    };
    if parts.len() < 3 {
        return None;
    }
    Some(parts[0].to_f64() + parts[1].to_f64() / 60.0 + parts[2].to_f64() / 3600.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_reported_as_error() {
        let parsed = parse(Path::new("this-file-does-not-exist.jpg"));
        assert!(matches!(parsed.gps, GpsState::Error(_)));
    }
}
