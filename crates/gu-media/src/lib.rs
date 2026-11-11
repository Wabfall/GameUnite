//! Reduced images (WebP) cached on disk.

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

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

    /// Cache file for a source: changes when the source's size or date changes.
    pub fn cache_path(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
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
        Ok(self
            .dir
            .join(&hex[..2])
            .join(format!("{}.webp", &hex[..32])))
    }

    pub fn thumbnail(&self, src: &Path, size: ThumbSize) -> Result<PathBuf, MediaError> {
        let out = self.cache_path(src, size)?;
        if out.is_file() {
            return Ok(out);
        }
        let img = image::open(src).map_err(|source| MediaError::Image {
            path: src.to_path_buf(),
            source,
        })?;
        let w = size.width();
        let img = if img.width() > w {
            img.resize(w, u32::MAX, FilterType::Triangle)
        } else {
            img
        };
        let parent = out.parent().expect("cache path has a parent");
        std::fs::create_dir_all(parent).map_err(io(parent))?;
        let tmp = out.with_extension("tmp");
        DynamicImage::ImageRgba8(img.to_rgba8())
            .save_with_format(&tmp, ImageFormat::WebP)
            .map_err(|source| MediaError::Image {
                path: src.to_path_buf(),
                source,
            })?;
        std::fs::rename(&tmp, &out).map_err(io(&out))?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};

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
        assert!(matches!(
            cache.thumbnail(&tmp.path().join("none.png"), ThumbSize::Poster),
            Err(MediaError::Io { .. })
        ));
    }
}
