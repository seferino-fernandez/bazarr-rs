use crate::Error;
use std::fs::File;
#[cfg(any(test, feature = "test-util"))]
use std::io::Read;
use std::path::Path;

/// Largest subtitle file [`SubtitleUpload::from_path`] accepts: 2 `MiB`.
pub const MAX_SUBTITLE_UPLOAD_BYTES: u64 = 2 * 1024 * 1024;

/// Extensions Bazarr v1.6.2 accepts on upload, lowercase and without the dot.
///
/// Mirrors `SUBTITLE_EXTENSIONS` in upstream `subliminal_patch/core.py`, which
/// the upload endpoints match against the lowercased filename extension.
pub const SUBTITLE_EXTENSIONS: [&str; 8] = ["srt", "sub", "smi", "txt", "ssa", "ass", "mpl", "vtt"];

/// Holds a subtitle file opened for upload: its filename, open handle and
/// length.
///
/// Bazarr validates subtitle formats from filename extensions, so the
/// filename keeps an extension Bazarr accepts. Build one with
/// [`SubtitleUpload::from_path`]. The file is streamed when the upload is
/// sent, not read into memory first.
#[derive(Debug)]
pub struct SubtitleUpload {
    filename: String,
    file: File,
    size: u64,
}

impl SubtitleUpload {
    /// Opens the subtitle file at `path` for upload.
    ///
    /// The extension must be one Bazarr accepts (matched case-insensitively),
    /// `path` must resolve to a regular file, and the file may hold at most
    /// [`MAX_SUBTITLE_UPLOAD_BYTES`]. The upload filename is the basename of
    /// `path`.
    ///
    /// The file type is checked on the path before opening, because opening a
    /// FIFO blocks, and again on the opened handle. A path swapped for a FIFO
    /// between those two checks can still block the open; closing that race
    /// needs a non-blocking open, which the standard library does not expose
    /// portably. The opened handle is kept and sent, so the path is never
    /// opened a second time.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::io::Write;
    /// use bazarr_core::models::SubtitleUpload;
    ///
    /// let mut file = tempfile::Builder::new().suffix(".srt").tempfile()?;
    /// file.write_all(b"1\n00:00:01,000 --> 00:00:02,000\nHello\n")?;
    /// let upload = SubtitleUpload::from_path(file.path())?;
    /// assert!(upload.filename().ends_with(".srt"));
    /// assert_eq!(upload.size(), 38);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for `path` when it has no filename
    /// component, when its extension is missing or not a Bazarr subtitle
    /// extension, when it is not a regular file once symlinks are followed,
    /// when the file exceeds [`MAX_SUBTITLE_UPLOAD_BYTES`], or when it cannot
    /// be read. A read failure names the path and the kind of I/O error.
    pub fn from_path(path: &Path) -> crate::Result<Self> {
        let filename = upload_filename(path)?;
        let rejected = |problem: &str| {
            Error::invalid_input(
                "path",
                format!("subtitle file {} {problem}", path.display()),
            )
        };
        if !has_subtitle_extension(path) {
            return Err(rejected(
                "has an unsupported extension (expected one of: .srt, .sub, .smi, .txt, \
                 .ssa, .ass, .mpl, .vtt)",
            ));
        }
        let read_error =
            |err: std::io::Error| rejected(&format!("could not be read: {}", err.kind()));
        if !std::fs::metadata(path).map_err(read_error)?.is_file() {
            return Err(rejected("is not a regular file"));
        }
        let file = File::open(path).map_err(read_error)?;
        let metadata = file.metadata().map_err(read_error)?;
        if !metadata.is_file() {
            return Err(rejected("is not a regular file"));
        }
        let size = metadata.len();
        if size > MAX_SUBTITLE_UPLOAD_BYTES {
            return Err(rejected("exceeds the 2 MiB upload limit"));
        }
        Ok(Self {
            filename,
            file,
            size,
        })
    }

    /// Returns the upload filename, the basename of the path it was opened
    /// from.
    #[must_use]
    pub fn filename(&self) -> &str {
        &self.filename
    }

    /// Returns the file's length in bytes when it was opened.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Splits the upload into its filename, open file and length.
    pub(crate) fn into_parts(self) -> (String, File, u64) {
        (self.filename, self.file, self.size)
    }

    /// Reads the whole file, for transports that record the upload rather
    /// than stream it.
    #[cfg(any(test, feature = "test-util"))]
    pub(crate) fn into_contents(self) -> std::io::Result<(String, Vec<u8>)> {
        let mut bytes = Vec::new();
        self.file.take(self.size).read_to_end(&mut bytes)?;
        Ok((self.filename, bytes))
    }
}

/// Reports whether `path` ends in an extension Bazarr accepts for upload.
fn has_subtitle_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            SUBTITLE_EXTENSIONS
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
}

/// Extracts the basename used for a subtitle upload.
pub(super) fn upload_filename(path: &Path) -> crate::Result<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Error::invalid_input(
                "path",
                format!("subtitle path {} has no filename", path.display()),
            )
        })
}
