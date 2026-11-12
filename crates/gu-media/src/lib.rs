//! Reduced images (JPEG, or lossless WebP when they have transparency) cached on disk.

pub mod range;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThumbSize {
    /// Covers in rows and grids.
    Poster,
    /// Wide tiles.
    Wide,
    /// Full-screen backgrounds.
    Backdrop,
}

impl ThumbSize {
    pub fn width(self) -> u32 {
        match self {
            ThumbSize::Poster => 240,
            ThumbSize::Wide => 560,
            ThumbSize::Backdrop => 1280,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("I/O error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot read image {path}: {source}")]
    Image {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },
    #[error("image {path} is known unreadable (cached)")]
    KnownBad { path: PathBuf },
}

/// Notes a permanent decode failure next to the thumbnails of this source version.
fn mark_bad(marker: &Path) {
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(marker, b"");
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> MediaError + '_ {
    move |source| MediaError::Io {
        path: path.to_path_buf(),
        source,
    }
}

pub struct ThumbCache {
    dir: PathBuf,
}

impl ThumbCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Cache file name without extension: changes when the source's size or date changes.
    /// The extension (`jpg` or `webp`) depends on whether the image has transparency.
    fn cache_stem(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
        let meta = std::fs::metadata(src).map_err(io(src))?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let mut h = blake3::Hasher::new();
        h.update(src.to_string_lossy().as_bytes());
        h.update(&meta.len().to_le_bytes());
        h.update(&mtime.to_le_bytes());
        h.update(&size.width().to_le_bytes());
        let hex = h.finalize().to_hex();
        let hex = hex.as_str();
        Ok(self.dir.join(&hex[..2]).join(&hex[..32]))
    }

    pub fn thumbnail(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
        let stem = self.cache_stem(src, size)?;
        for ext in ["jpg", "webp"] {
            let cached = stem.with_extension(ext);
            if cached.is_file() {
                return Ok(cached);
            }
        }
        // A file that could not be decoded is not decoded again for every display.
        let bad = stem.with_extension("bad");
        if bad.is_file() {
            return Err(MediaError::KnownBad {
                path: src.to_path_buf(),
            });
        }
        // By content, not by extension: Steam and scrapers save PNG files as `.jpg`.
        let decoded = image::ImageReader::open(src)
            .and_then(|r| r.with_guessed_format())
            .map_err(image::ImageError::IoError)
            .and_then(|r| r.decode());
        let img = match decoded {
            Ok(img) => img,
            Err(source) => {
                if !matches!(source, image::ImageError::IoError(_)) {
                    mark_bad(&bad);
                }
                return Err(MediaError::Image {
                    path: src.to_path_buf(),
                    source,
                });
            }
        };
        let w = size.width();
        let img = if img.width() > w {
            img.resize(w, u32::MAX, FilterType::Triangle)
        } else {
            img
        };
        let opaque = !img.color().has_alpha();
        let out = stem.with_extension(if opaque { "jpg" } else { "webp" });
        let parent = out.parent().expect("cache path has a parent");
        std::fs::create_dir_all(parent).map_err(io(parent))?;
        let tmp = out.with_extension(format!(
            "{}.{}.tmp",
            std::process::id(),
            TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let encoded = if opaque {
            std::fs::File::create(&tmp).map_err(io(&tmp)).and_then(|f| {
                let rgb = img.to_rgb8();
                JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 85)
                    .encode_image(&rgb)
                    .map_err(|source| MediaError::Image {
                        path: src.to_path_buf(),
                        source,
                    })
            })
        } else {
            DynamicImage::ImageRgba8(img.to_rgba8())
                .save_with_format(&tmp, ImageFormat::WebP)
                .map_err(|source| MediaError::Image {
                    path: src.to_path_buf(),
                    source,
                })
        };
        if let Err(e) = encoded {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        if let Err(e) = std::fs::rename(&tmp, &out) {
            let _ = std::fs::remove_file(&tmp);
            // A concurrent worker may have produced the same file.
            if !out.is_file() {
                return Err(MediaError::Io {
                    path: out,
                    source: e,
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, Rgba};

    fn png(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let p = dir.join(name);
        ImageBuffer::from_pixel(w, h, Rgb([200u8, 30, 30]))
            .save(&p)
            .unwrap();
        p
    }

    #[test]
    fn shrinks_once_and_reuses_the_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let src = png(tmp.path(), "big.png", 1000, 500);
        let cache = ThumbCache::new(tmp.path().join("thumbs"));
        let out = cache.thumbnail(&src, ThumbSize::Poster).unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (240, 120));
        let modified = std::fs::metadata(&out).unwrap().modified().unwrap();
        let again = cache.thumbnail(&src, ThumbSize::Poster).unwrap();
        assert_eq!(again, out);
        assert_eq!(
            std::fs::metadata(&again).unwrap().modified().unwrap(),
            modified
        );
        assert_ne!(cache.thumbnail(&src, ThumbSize::Wide).unwrap(), out);
    }

    #[test]
    fn a_png_named_jpg_is_read_by_its_content() {
        let tmp = tempfile::tempdir().unwrap();
        let png = png(tmp.path(), "cover.png", 600, 900);
        let src = tmp.path().join("library_600x900.jpg");
        std::fs::rename(&png, &src).unwrap();
        let out = ThumbCache::new(tmp.path().join("t"))
            .thumbnail(&src, ThumbSize::Poster)
            .unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (240, 360));
    }

    #[test]
    fn never_upscales() {
        let tmp = tempfile::tempdir().unwrap();
        let src = png(tmp.path(), "small.png", 100, 50);
        let out = ThumbCache::new(tmp.path().join("t"))
            .thumbnail(&src, ThumbSize::Backdrop)
            .unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (100, 50));
    }

    #[test]
    fn corrupt_and_missing_images_are_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("bad.png");
        std::fs::write(&bad, b"not an image").unwrap();
        let cache = ThumbCache::new(tmp.path().join("t"));
        assert!(matches!(
            cache.thumbnail(&bad, ThumbSize::Poster),
            Err(MediaError::Image { .. })
        ));
        assert!(
            matches!(
                cache.thumbnail(&bad, ThumbSize::Poster),
                Err(MediaError::KnownBad { .. })
            ),
            "a failed image is not decoded again"
        );
        assert!(matches!(
            cache.thumbnail(&tmp.path().join("none.png"), ThumbSize::Poster),
            Err(MediaError::Io { .. })
        ));
        // The source changed: it is tried again.
        std::fs::write(&bad, b"a different not-an-image, longer").unwrap();
        assert!(matches!(
            cache.thumbnail(&bad, ThumbSize::Poster),
            Err(MediaError::Image { .. })
        ));
    }

    /// Photo-like image: smooth gradients plus light noise.
    fn noisy_rgb(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
        let p = dir.join(name);
        let mut seed = 12345u32;
        ImageBuffer::from_fn(w, h, |x, y| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (seed >> 28) as u8;
            Rgb([
                ((x * 255 / w) as u8).saturating_add(n),
                ((y * 255 / h) as u8).saturating_add(n),
                (((x + y) * 255 / (w + h)) as u8).saturating_add(n),
            ])
        })
        .save(&p)
        .unwrap();
        p
    }

    #[test]
    fn opaque_is_jpeg_and_small_transparent_is_webp() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = ThumbCache::new(tmp.path().join("t"));
        let rgb = png(tmp.path(), "rgb.png", 400, 300);
        let out = cache.thumbnail(&rgb, ThumbSize::Poster).unwrap();
        assert_eq!(out.extension().unwrap(), "jpg");
        let rgba = tmp.path().join("rgba.png");
        ImageBuffer::from_pixel(400, 300, Rgba([200u8, 30, 30, 128]))
            .save(&rgba)
            .unwrap();
        let out = cache.thumbnail(&rgba, ThumbSize::Poster).unwrap();
        assert_eq!(out.extension().unwrap(), "webp");
        assert_eq!(cache.thumbnail(&rgba, ThumbSize::Poster).unwrap(), out);
        let big = noisy_rgb(tmp.path(), "noisy.png", 1000, 1000);
        let out = cache.thumbnail(&big, ThumbSize::Backdrop).unwrap();
        assert_eq!(image::image_dimensions(&out).unwrap(), (1000, 1000));
        assert!(std::fs::metadata(&out).unwrap().len() < 300_000);
    }
}
