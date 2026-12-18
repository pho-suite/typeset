//! Local PDF annotation notes per project, stored beside recovery drafts. Nothing is shared.

use std::{
    fs,
    io::{self, Read as _, Write as _},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const MAX_BYTES: u64 = 512 * 1024;
const MAX_ANNOTATIONS: usize = 500;
const MAX_TEXT: usize = 2000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PdfAnnotation {
    /// 1-based PDF page number.
    pub page: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub text: String,
}

impl PdfAnnotation {
    pub(crate) fn valid(&self) -> bool {
        self.page >= 1
            && [self.x, self.y, self.width, self.height].iter().all(|value| value.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.height > 0.0
            && self.width <= 100_000.0
            && self.height <= 100_000.0
            && !self.text.trim().is_empty()
            && self.text.chars().count() <= MAX_TEXT
    }
}

pub(crate) fn path(dir: &Path, root: &Path) -> PathBuf {
    let hash =
        root.as_os_str().as_encoded_bytes().iter().fold(0xcbf29ce484222325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3));
    dir.join(format!("pdf-annotations-{hash:016x}.json"))
}

pub(crate) fn load(path: &Path) -> Result<Vec<PdfAnnotation>, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("could not read PDF annotations: {error}")),
    };
    if !file.metadata().map_err(|error| error.to_string())?.is_file() {
        return Err("the PDF annotations path is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|error| format!("could not read PDF annotations: {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("the PDF annotations file is too large".into());
    }
    let annotations: Vec<PdfAnnotation> =
        serde_json::from_slice(&bytes).map_err(|error| format!("the PDF annotations file is not valid JSON: {error}"))?;
    if annotations.len() > MAX_ANNOTATIONS {
        return Err(format!("the PDF annotations file has too many entries (limit {MAX_ANNOTATIONS})"));
    }
    Ok(annotations.into_iter().filter(PdfAnnotation::valid).collect())
}

pub(crate) fn save(path: &Path, annotations: &[PdfAnnotation]) -> Result<(), String> {
    let annotations: Vec<&PdfAnnotation> = annotations.iter().filter(|annotation| annotation.valid()).collect();
    if annotations.len() > MAX_ANNOTATIONS {
        return Err(format!("too many PDF annotations (limit {MAX_ANNOTATIONS})"));
    }
    let bytes = serde_json::to_vec(&annotations).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("the PDF annotations file would be too large".into());
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_file() {
                return Err("refusing to save PDF annotations over a symlink or non-file".into());
            }
            if metadata.len() > MAX_BYTES {
                return Err("refusing to overwrite an oversized PDF annotations file".into());
            }
            let opened = fs::File::open(path).map_err(|error| format!("refusing to overwrite unreadable PDF annotations: {error}"))?;
            let mut existing = Vec::new();
            opened
                .take(MAX_BYTES + 1)
                .read_to_end(&mut existing)
                .map_err(|error| format!("refusing to overwrite unreadable PDF annotations: {error}"))?;
            if existing.len() as u64 > MAX_BYTES {
                return Err("refusing to overwrite an oversized PDF annotations file".into());
            }
            let Ok(existing) = serde_json::from_slice::<Vec<PdfAnnotation>>(&existing) else {
                return Err("refusing to overwrite unreadable PDF annotations".into());
            };
            if existing.len() > MAX_ANNOTATIONS {
                return Err("refusing to overwrite PDF annotations with too many entries".into());
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("could not inspect the PDF annotations path: {error}")),
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut file = tempfile::Builder::new()
        .prefix(".pdf-annotations-")
        .tempfile_in(path.parent().unwrap_or(Path::new(".")))
        .map_err(|error| error.to_string())?;
    file.write_all(&bytes).map_err(|error| error.to_string())?;
    file.as_file().sync_all().map_err(|error| error.to_string())?;
    file.persist(path).map_err(|error| error.error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotations_roundtrip_and_reject_invalid_entries() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("annotations.json");
        let good = PdfAnnotation { page: 2, x: 10.0, y: 20.0, width: 30.0, height: 15.0, text: "Check this figure".into() };
        let bad = PdfAnnotation { page: 0, x: 0.0, y: 0.0, width: 1.0, height: 1.0, text: "bad page".into() };
        save(&file, std::slice::from_ref(&good)).unwrap();
        assert_eq!(load(&file).unwrap(), vec![good.clone()]);
        save(&file, &[good.clone(), bad]).unwrap();
        assert_eq!(load(&file).unwrap(), vec![good.clone()]);
        let empty = PdfAnnotation { page: 1, x: 0.0, y: 0.0, width: 1.0, height: 1.0, text: "  ".into() };
        assert!(!empty.valid());
        save(&file, &[empty]).unwrap();
        assert!(load(&file).unwrap().is_empty());
        fs::write(&file, "not json").unwrap();
        assert!(save(&file, &[good]).unwrap_err().contains("refusing to overwrite unreadable"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "not json");
    }
}
