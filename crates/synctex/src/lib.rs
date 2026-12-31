//! A small, tolerant SyncTeX reader.
//!
//! Implemented from the public SyncTeX file description. It intentionally supports the subset a
//! viewer needs: source file/line to PDF point, and PDF point to source line. It does not try to
//! reproduce every box in the file.
//!
//! Coordinates are in PDF points (1/72 inch) from the top-left of the page, with Y increasing down.

#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader},
    path::{Component, Path, PathBuf},
};

/// Bounds for a streamed decompressed index (not the compressed file size).
const MAX_STREAM_BYTES: u64 = 512 * 1024 * 1024;
/// One malformed line cannot make the parser allocate without bound.
const MAX_LINE_BYTES: usize = 1024 * 1024;
/// Above this many records the index is rejected explicitly instead of silently losing its tail.
const MAX_RECORDS: usize = 2_000_000;

#[derive(Debug, thiserror::Error)]
pub enum SyncTexError {
    #[error("SyncTeX stream is larger than {MAX_STREAM_BYTES} bytes")]
    TooLarge,
    #[error("SyncTeX line is larger than {MAX_LINE_BYTES} bytes")]
    LineTooLong,
    #[error("SyncTeX input has more than {MAX_RECORDS} records")]
    TooManyRecords,
    #[error("SyncTeX gzip stream is invalid: {0}")]
    Gzip(String),
    #[error("SyncTeX input is not UTF-8")]
    Utf8,
    #[error("could not read SyncTeX input: {0}")]
    Io(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub page: u32,
    pub tag: u32,
    pub line: u32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub kind: char,
}

impl Record {
    fn center(&self) -> (f32, f32) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }
}

#[derive(Clone, Debug, Default)]
pub struct SyncIndex {
    inputs: HashMap<u32, String>,
    records: Vec<Record>,
    pages: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForwardPoint {
    pub page: u32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InversePoint {
    pub file: PathBuf,
    pub line: u32,
}

/// Why a SyncTeX query did or did not produce a position.
#[derive(Clone, Debug, PartialEq)]
pub enum SyncResult<T> {
    Found(T),
    /// The file is not in the index, or only has inputs with no typeset records.
    NoRecordForFile,
    /// The requested page has no valid source records.
    NoRecordForPage,
    /// No index was loaded for the current build/session.
    IndexMissing,
}

impl<T> SyncResult<T> {
    pub fn found(self) -> Option<T> {
        match self {
            Self::Found(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_found(&self) -> bool {
        matches!(self, Self::Found(_))
    }

    pub fn reason(&self) -> Option<&'static str> {
        match self {
            Self::Found(_) => None,
            Self::NoRecordForFile => Some("no_record_for_file"),
            Self::NoRecordForPage => Some("no_record_for_page"),
            Self::IndexMissing => Some("index_missing"),
        }
    }
}

impl SyncIndex {
    /// Parse a `.synctex` or `.synctex.gz` file from bytes without materialising the decompressed
    /// text as one string. Gzip is detected from the magic bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, SyncTexError> {
        let reader = BufReader::new(bytes);
        if bytes.starts_with(&[0x1f, 0x8b]) {
            Self::parse_reader(BufReader::new(flate2::read::GzDecoder::new(reader))).map_err(as_gzip_error)
        } else {
            Self::parse_reader(reader)
        }
    }

    /// Stream a `.synctex` or `.synctex.gz` file from disk.
    pub fn parse_file(path: &Path) -> Result<Self, SyncTexError> {
        let file = File::open(path).map_err(|error| SyncTexError::Io(error.to_string()))?;
        let mut reader = BufReader::new(file);
        let gzip = reader.fill_buf().map_err(|error| SyncTexError::Io(error.to_string()))?.starts_with(&[0x1f, 0x8b]);
        if gzip {
            Self::parse_reader(BufReader::new(flate2::read::GzDecoder::new(reader))).map_err(as_gzip_error)
        } else {
            Self::parse_reader(reader)
        }
    }

    /// Stream lines from any reader, parsing each line into records as it arrives.
    pub fn parse_reader(mut reader: impl BufRead) -> Result<Self, SyncTexError> {
        let mut index = Self::default();
        let mut unit = 1.0_f64;
        let mut magnification = 1000.0_f64;
        let mut x_offset = 0.0_f64;
        let mut y_offset = 0.0_f64;
        let mut in_content = false;
        let mut current_page = 0_u32;
        let mut total = 0_u64;
        let mut buf = Vec::new();
        loop {
            let read = read_bounded_line(&mut reader, &mut buf)?;
            if read == 0 {
                break;
            }
            total = total.saturating_add(read as u64);
            if total > MAX_STREAM_BYTES {
                return Err(SyncTexError::TooLarge);
            }
            let line = std::str::from_utf8(&buf).map_err(|_| SyncTexError::Utf8)?;
            let line = line.strip_suffix('\n').unwrap_or(line);
            let line = line.strip_suffix('\r').unwrap_or(line);
            // SyncTeX may introduce new input files after `Content:` (when TeX opens an
            // \input or \include later), so `Input:` is parsed in both states.
            if let Some(rest) = line.strip_prefix("Input:") {
                if let Some((tag, path)) = rest.split_once(':')
                    && let Ok(tag) = tag.parse::<u32>()
                {
                    let path: PathBuf = Path::new(path).components().collect();
                    index.inputs.insert(tag, path.to_string_lossy().into_owned());
                }
                continue;
            }
            if !in_content {
                if let Some(rest) = line.strip_prefix("Unit:") {
                    unit = rest.trim().parse().unwrap_or(1.0);
                } else if let Some(rest) = line.strip_prefix("Magnification:") {
                    magnification = rest.trim().parse().unwrap_or(1000.0);
                } else if let Some(rest) = line.strip_prefix("X Offset:") {
                    x_offset = rest.trim().parse().unwrap_or(0.0);
                } else if let Some(rest) = line.strip_prefix("Y Offset:") {
                    y_offset = rest.trim().parse().unwrap_or(0.0);
                } else if line.trim() == "Content:" {
                    in_content = true;
                }
                continue;
            }

            if line.starts_with('!') || line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix('{') {
                current_page = rest.trim().parse().unwrap_or(0);
                index.pages = index.pages.max(current_page);
                continue;
            }
            if line.starts_with('}') {
                current_page = 0;
                continue;
            }
            if current_page == 0 {
                continue;
            }
            let Some(kind) = line.chars().next() else { continue };
            if !matches!(kind, 'h' | 'v' | 'g' | 'x' | 'k' | 'r' | '$' | '[' | '(') {
                continue;
            }
            if let Some(record) = parse_record(kind, &line[kind.len_utf8()..], current_page, unit, magnification, x_offset, y_offset) {
                if index.records.len() >= MAX_RECORDS {
                    return Err(SyncTexError::TooManyRecords);
                }
                index.records.push(record);
            }
        }
        Ok(index)
    }

    pub fn parse_text(text: &str) -> Result<Self, SyncTexError> {
        Self::parse_reader(BufReader::new(text.as_bytes()))
    }

    pub fn page_count(&self) -> u32 {
        self.pages
    }

    pub fn record_count(&self) -> usize {
        self.records.len()
    }

    pub fn inputs(&self) -> &HashMap<u32, String> {
        &self.inputs
    }

    /// Resolve input paths against the compiler's working directory before querying with full paths.
    pub fn resolve_inputs(&mut self, build_dir: &Path) {
        let absolute = std::path::absolute(build_dir).ok();
        let build_dir = absolute.as_deref().unwrap_or(build_dir);
        for path in self.inputs.values_mut() {
            *path = canonical_key(&build_dir.join(path.as_str()));
        }
    }

    /// Find the PDF point nearest to `line` in `file`, or explain why there is none.
    pub fn forward(&self, file: &Path, line: u32) -> SyncResult<ForwardPoint> {
        let wanted = canonical_key(file);
        let tags: Vec<u32> = self.inputs.iter().filter(|(_, path)| **path == wanted).map(|(tag, _)| *tag).collect();
        if tags.is_empty() {
            return SyncResult::NoRecordForFile;
        }

        let mut best: Option<&Record> = None;
        let mut best_distance = u32::MAX;
        for record in &self.records {
            if !tags.contains(&record.tag) {
                continue;
            }
            let distance = record.line.abs_diff(line);
            if distance < best_distance || (distance == best_distance && best.is_none_or(|b| record.page < b.page)) {
                best = Some(record);
                best_distance = distance;
            }
            if distance == 0 {
                break;
            }
        }
        match best {
            Some(record) => {
                // Real pdfLaTeX often emits the outer line box first: its
                // left-margin origin can be closer to the preceding line
                // than to any text on this line. Keep the selected source
                // line, tag and page, but prefer its first actual text
                // point when present, so the highlight is on the text.
                let point = self
                    .records
                    .iter()
                    .find(|candidate| {
                        candidate.kind == 'x' && candidate.page == record.page && candidate.tag == record.tag && candidate.line == record.line
                    })
                    .unwrap_or(record);
                SyncResult::Found(ForwardPoint { page: point.page, x: point.x, y: point.y })
            }
            None => SyncResult::NoRecordForFile,
        }
    }

    /// Find the source line nearest to a PDF point on `page` (1-based), or explain why there is none.
    pub fn inverse(&self, page: u32, x: f32, y: f32) -> SyncResult<InversePoint> {
        let mut best: Option<(&Record, &str, f32)> = None;
        for record in &self.records {
            if record.page != page {
                continue;
            }
            let Some(file) = self.inputs.get(&record.tag) else { continue };
            let (cx, cy) = record.center();
            let distance = (cx - x).powi(2) + (cy - y).powi(2);
            if best.is_none_or(|(_, _, best_distance)| distance < best_distance) {
                best = Some((record, file.as_str(), distance));
            }
        }
        match best {
            Some((record, file, _)) => SyncResult::Found(InversePoint { file: PathBuf::from(file), line: record.line }),
            None => SyncResult::NoRecordForPage,
        }
    }
}

/// Reads one line into `buf` without ever growing it past `MAX_LINE_BYTES`, even when the
/// reader delivers a huge run without a newline.
fn read_bounded_line(reader: &mut impl BufRead, buf: &mut Vec<u8>) -> Result<usize, SyncTexError> {
    buf.clear();
    let mut total = 0usize;
    loop {
        let available = reader.fill_buf().map_err(|error| SyncTexError::Io(error.to_string()))?;
        if available.is_empty() {
            break;
        }
        if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
            let take = newline + 1;
            if total.saturating_add(take) > MAX_LINE_BYTES {
                return Err(SyncTexError::LineTooLong);
            }
            buf.extend_from_slice(&available[..take]);
            reader.consume(take);
            total += take;
            break;
        }
        let len = available.len();
        if total.saturating_add(len) > MAX_LINE_BYTES {
            return Err(SyncTexError::LineTooLong);
        }
        buf.extend_from_slice(available);
        reader.consume(len);
        total += len;
    }
    Ok(total)
}

fn as_gzip_error(error: SyncTexError) -> SyncTexError {
    match error {
        SyncTexError::Io(message) => SyncTexError::Gzip(message),
        other => other,
    }
}

fn parse_record(kind: char, body: &str, page: u32, unit: f64, magnification: f64, x_offset: f64, y_offset: f64) -> Option<Record> {
    let (head, rest) = body.split_once(':')?;
    let mut header = head.split(',');
    let tag = header.next()?.trim().parse::<u32>().ok()?;
    // SyncTeX may include a third column field after the line; it is not needed here.
    let line = header.next()?.trim().parse::<u32>().ok()?;
    let mut parts = rest.split(':');
    let coordinates = parts.next()?;
    let (x, y) = coordinates.split_once(',')?;
    let x = x.trim().parse::<f64>().ok()?;
    let y = y.trim().parse::<f64>().ok()?;
    let dimensions = parts.next().unwrap_or_default();
    let mut dims = dimensions.split(',');
    let width = dims.next().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
    let height = dims.next().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);

    // SyncTeX stores scaled points; convert to PDF points (1/72 inch).
    let factor = unit * magnification / 1000.0 / 65_536.0 * 72.0 / 72.27;
    Some(Record {
        page,
        tag,
        line,
        x: ((x + x_offset) * factor) as f32,
        y: ((y + y_offset) * factor) as f32,
        width: (width * factor) as f32,
        height: (height * factor) as f32,
        kind,
    })
}

fn canonical_key(path: &Path) -> String {
    let path = path.canonicalize().unwrap_or_else(|_| {
        // ponytail: lexical fallback for missing inputs; resolve symlinks only when the whole path exists.
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => match normalized.components().next_back() {
                    Some(Component::Normal(_)) => {
                        normalized.pop();
                    }
                    Some(Component::RootDir) => {}
                    _ => normalized.push(component),
                },
                _ => normalized.push(component),
            }
        }
        normalized
    });
    #[cfg(windows)]
    {
        return path.to_string_lossy().to_lowercase();
    }
    #[cfg(not(windows))]
    {
        path.to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"SyncTeX Version:1
Input:1:/project/main.tex
Input:2:/project/sections/method.tex
Output:pdf
Magnification:1000
Unit:1
X Offset:0
Y Offset:0
Content:
!100
{1
[1,5:1000000,2000000:500000,400000,0
(1,5:1000000,2000000:500000,400000,0
h1,6:1200000,2100000:300000,100000,0
g1,6:1200000,2100000
x1,6:1300000,2100000
)
]
[2,12:1500000,3000000:600000,500000,0
h2,12:1500000,3000000:600000,500000,0
]
}1
Postamble:
"#;

    #[test]
    fn reads_inputs_and_pages() {
        let index = SyncIndex::parse_text(SAMPLE).unwrap();
        assert_eq!(index.page_count(), 1);
        assert!(index.record_count() >= 4);
        assert_eq!(index.inputs().len(), 2);
    }

    #[test]
    fn forward_finds_the_matching_line() {
        let index = SyncIndex::parse_text(SAMPLE).unwrap();
        let point = index.forward(Path::new("/project/main.tex"), 6).found().unwrap();
        assert_eq!(point.page, 1);
        assert!(point.x > 0.0 && point.y > 0.0);
    }

    #[test]
    fn forward_prefers_actual_text_on_selected_line_page_and_tag_only() {
        let text = "Input:1:/project/main.tex\nInput:2:/project/other.tex\nContent:\n{1\n(1,8:1000000,2000000:8000000,400000,0\nx1,8:3000000,2000000\nx1,8:4000000,2000000\nx1,10:5000000,3000000\n(2,11:1000000,5000000:8000000,400000,0\n}1\n{2\nx1,8:9000000,1000000\nx2,11:9000000,1000000\n}2\n";
        let index = SyncIndex::parse_text(text).unwrap();
        let first_text = index.records.iter().find(|record| record.kind == 'x' && record.page == 1 && record.tag == 1 && record.line == 8).unwrap();
        let point = index.forward(Path::new("/project/main.tex"), 8).found().unwrap();
        assert_eq!((point.page, point.x, point.y), (first_text.page, first_text.x, first_text.y));
        // Equidistant source lines on the same page still choose the first.
        assert_eq!(index.forward(Path::new("/project/main.tex"), 9).found().unwrap(), point);
        // A text point on a later page does not override the selected page.
        let fallback = index.records.iter().find(|record| record.kind == '(' && record.tag == 2).unwrap();
        let other = index.forward(Path::new("/project/other.tex"), 11).found().unwrap();
        assert_eq!((other.page, other.x, other.y), (fallback.page, fallback.x, fallback.y));
    }

    #[test]
    fn forward_falls_back_to_the_nearest_line() {
        let index = SyncIndex::parse_text(SAMPLE).unwrap();
        let point = index.forward(Path::new("/project/main.tex"), 7).found().unwrap();
        assert_eq!(point.page, 1);
    }

    #[test]
    fn resolves_full_paths_without_guessing_from_the_basename() {
        // Original example: two inputs have the same basename, and neither needs to exist.
        let text = "Input:1:./first/generated/../chapter.tex\nInput:2:second/chapter.tex\nContent:\n{1\nh1,5:0,0\n}1\n{2\nh2,5:0,0\n}2\n";
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut index = SyncIndex::parse_text(text).unwrap();
        index.resolve_inputs(root);
        let first = root.join("first/chapter.tex");
        let second = root.join("second/chapter.tex");
        let first_point = index.forward(&first, 5).found().unwrap();
        let second_point = index.forward(&second, 5).found().unwrap();
        assert_ne!(first_point.page, second_point.page);
        assert_eq!(index.inverse(first_point.page, first_point.x, first_point.y).found().unwrap().file, first);
        assert_eq!(index.inverse(second_point.page, second_point.x, second_point.y).found().unwrap().file, second);
        assert_eq!(index.forward(&root.join("other/chapter.tex"), 5), SyncResult::NoRecordForFile);
    }

    #[test]
    fn inverse_finds_a_source_line() {
        let index = SyncIndex::parse_text(SAMPLE).unwrap();
        // Around the first record's center.
        let point = index.inverse(1, 19.0, 33.0).found().unwrap();
        assert_eq!(point.file, PathBuf::from("/project/main.tex"));
        assert_eq!(point.line, 5);
    }

    #[test]
    fn inverse_reports_a_page_without_records() {
        let index = SyncIndex::parse_text(SAMPLE).unwrap();
        assert_eq!(index.inverse(9, 10.0, 10.0), SyncResult::NoRecordForPage);
    }

    #[test]
    fn forward_reports_a_file_with_no_typeset_records() {
        let text = "Input:1:/project/main.tex\nInput:2:/project/macros.tex\nContent:\n{1\nh1,5:0,0\n}1\n";
        let index = SyncIndex::parse_text(text).unwrap();
        assert_eq!(index.forward(Path::new("/project/macros.tex"), 2), SyncResult::NoRecordForFile);
        assert_eq!(index.forward(Path::new("/project/missing.tex"), 2), SyncResult::NoRecordForFile);
    }

    #[test]
    fn inputs_after_content_are_recorded_and_rule_records_kept() {
        let text = "Input:1:/project/main.tex\nContent:\n{1\nh1,3:0,0:10,10,0\nInput:2:/project/chapter.tex\n{2\nr2,7:100,200:30,40,0\n}2\n}1\n";
        let index = SyncIndex::parse_text(text).unwrap();
        assert_eq!(index.inputs().get(&2).map(String::as_str), Some("/project/chapter.tex"));
        let point = index.forward(Path::new("/project/chapter.tex"), 7).found().unwrap();
        assert_eq!(point.page, 2);
        let inverse = index.inverse(2, 115.0, 220.0).found().unwrap();
        assert_eq!(inverse.file, PathBuf::from("/project/chapter.tex"));
        assert_eq!(inverse.line, 7);
    }

    #[test]
    fn records_accept_an_optional_column_field() {
        let text = "Input:1:/project/main.tex\nContent:\n{1\nh1,6,3:1200000,2100000:300000,100000,0\nx1,7,1:1300000,2100000\n}1\n";
        let index = SyncIndex::parse_text(text).unwrap();
        assert_eq!(index.record_count(), 2);
        assert_eq!(index.forward(Path::new("/project/main.tex"), 7).found().unwrap().page, 1);
    }

    #[test]
    fn accepts_gzip_and_streams_files() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(SAMPLE.as_bytes()).unwrap();
        let bytes = encoder.finish().unwrap();
        let index = SyncIndex::parse(&bytes).unwrap();
        assert_eq!(index.page_count(), 1);

        let path = std::env::temp_dir().join(format!(
            "pho-typeset-synctex-{}-{}.gz",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::write(&path, &bytes).unwrap();
        let streamed = SyncIndex::parse_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(streamed.record_count(), index.record_count());
        assert_eq!(streamed.forward(Path::new("/project/main.tex"), 6).found().unwrap().page, 1);
    }

    #[test]
    fn malformed_streams_are_errors_not_empty_indexes() {
        assert!(matches!(SyncIndex::parse(&[0x1f, 0x8b, 0, 1, 2]), Err(SyncTexError::Gzip(_))));
        assert!(matches!(SyncIndex::parse(&[0xff, 0xfe]), Err(SyncTexError::Utf8)));
        assert!(matches!(SyncIndex::parse_file(Path::new("/nonexistent/synctex.gz")), Err(SyncTexError::Io(_))));
    }

    #[test]
    fn oversized_lines_are_rejected() {
        let mut text = String::from("Content:\n{1\n");
        text.push_str(&"x".repeat(MAX_LINE_BYTES + 1));
        assert!(matches!(SyncIndex::parse(text.as_bytes()), Err(SyncTexError::LineTooLong)));
    }
}
