//! `gu://localhost/<id>/<kind>[?s=poster|wide|backdrop]` (WebView2: `http://gu.localhost/…`).
//! Thumbnails come from the cache; originals and videos are served with byte ranges.

use crate::state::{AppState, Want};
use gu_core::{GameId, MediaKind};
use gu_media::range::{mime_for, parse_range, ByteRange};
use gu_media::ThumbSize;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaRequest {
    pub id: GameId,
    pub want: Want,
    pub size: Option<ThumbSize>,
}

pub fn parse_media_path(path: &str, query: Option<&str>) -> Option<MediaRequest> {
    let mut parts = path.trim_start_matches('/').split('/');
    let id: GameId = parts.next()?.parse().ok()?;
    let want = match parts.next()? {
        "art" => Want::Art,
        k => Want::Kind(MediaKind::parse(k)?),
    };
    if parts.next().is_some() {
        return None;
    }
    let size = query
        .unwrap_or("")
        .split('&')
        .find_map(|kv| kv.strip_prefix("s="))
        .and_then(|s| match s {
            "poster" => Some(ThumbSize::Poster),
            "wide" => Some(ThumbSize::Wide),
            "backdrop" => Some(ThumbSize::Backdrop),
            _ => None,
        });
    Some(MediaRequest { id, want, size })
}

/// The interface (`http://tauri.localhost`) reads manuals with `fetch` (pdf.js): a request
/// from another origin, refused by WebView2 without this header. Images and videos load
/// without it.
const CORS: (header::HeaderName, &str) = (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");

fn status(code: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(code)
        .header(CORS.0, CORS.1)
        .body(Vec::new())
        .expect("valid response")
}

/// Whole file, or the asked byte range.
pub fn serve_file(path: &Path, range: Option<&str>) -> Response<Vec<u8>> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return status(StatusCode::NOT_FOUND);
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let builder = Response::builder()
        .header(CORS.0, CORS.1)
        .header(header::CONTENT_TYPE, mime_for(path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "max-age=3600");
    match parse_range(range, len) {
        ByteRange::Full => {
            let mut body = Vec::with_capacity(len as usize);
            if file.read_to_end(&mut body).is_err() {
                return status(StatusCode::INTERNAL_SERVER_ERROR);
            }
            builder
                .status(StatusCode::OK)
                .body(body)
                .expect("valid response")
        }
        ByteRange::Partial(start, end) => {
            let mut body = vec![0; (end - start + 1) as usize];
            if file.seek(SeekFrom::Start(start)).is_err() || file.read_exact(&mut body).is_err() {
                return status(StatusCode::INTERNAL_SERVER_ERROR);
            }
            builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
                .body(body)
                .expect("valid response")
        }
        ByteRange::Unsatisfiable => Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(CORS.0, CORS.1)
            .header(header::CONTENT_RANGE, format!("bytes */{len}"))
            .body(Vec::new())
            .expect("valid response"),
    }
}

/// Theme files are addressed without the theme id (`theme/bg.webp`): two themes can use the
/// same file name, so the webview must revalidate instead of reusing the other theme's copy.
fn no_cache(mut resp: Response<Vec<u8>>) -> Response<Vec<u8>> {
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-cache"),
    );
    resp
}

pub fn respond(state: &AppState, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = req.uri();
    if let Some(id) = uri
        .path()
        .trim_start_matches('/')
        .strip_prefix("theme-preview/")
    {
        return match state.theme_preview(id) {
            Some(p) => no_cache(serve_file(&p, None)),
            None => status(StatusCode::NOT_FOUND),
        };
    }
    if let Some(name) = uri.path().trim_start_matches('/').strip_prefix("theme/") {
        let range = req
            .headers()
            .get(header::RANGE)
            .and_then(|v| v.to_str().ok());
        return match state.theme_file(name) {
            Some(p) => no_cache(serve_file(&p, range)),
            None => status(StatusCode::NOT_FOUND),
        };
    }
    if let Some(name) = uri.path().trim_start_matches('/').strip_prefix("badge/") {
        if !crate::state::valid_badge_name(name) {
            return status(StatusCode::BAD_REQUEST);
        }
        let path = state
            .paths
            .cache_dir
            .join("cheevos")
            .join("badges")
            .join(name);
        let range = req
            .headers()
            .get(header::RANGE)
            .and_then(|v| v.to_str().ok());
        return serve_file(&path, range);
    }
    let Some(m) = parse_media_path(uri.path(), uri.query()) else {
        return status(StatusCode::BAD_REQUEST);
    };
    let path = match state.media_file(m.id, m.want) {
        Ok(Some(p)) => p,
        Ok(None) => return status(StatusCode::NOT_FOUND),
        Err(e) => {
            tracing::warn!("media {uri}: {e:#}");
            return status(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };
    if let Some(size) = m.size.filter(|_| mime_for(&path).starts_with("image/")) {
        return match state.thumbs.thumbnail(&path, size) {
            Ok(thumb) => serve_file(&thumb, None),
            Err(e) => {
                tracing::warn!("thumbnail {}: {e}", path.display());
                status(StatusCode::NOT_FOUND)
            }
        };
    }
    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok());
    serve_file(&path, range)
}

/// Registered as the `gu` scheme: answers off the main thread.
pub fn handler<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = ctx.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        responder.respond(respond(&state, &request));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_media_paths() {
        assert_eq!(
            parse_media_path("/12/cover", None),
            Some(MediaRequest {
                id: 12,
                want: Want::Kind(MediaKind::Cover),
                size: None
            })
        );
        assert_eq!(
            parse_media_path("/7/art", Some("s=backdrop")),
            Some(MediaRequest {
                id: 7,
                want: Want::Art,
                size: Some(ThumbSize::Backdrop)
            })
        );
        assert_eq!(
            parse_media_path("/7/3dbox", Some("s=poster&v=2"))
                .unwrap()
                .size,
            Some(ThumbSize::Poster)
        );
        assert_eq!(
            parse_media_path("/7/video", Some("s=huge")).unwrap().size,
            None
        );
        assert_eq!(parse_media_path("/x/cover", None), None);
        assert_eq!(parse_media_path("/7/nope", None), None);
        assert_eq!(parse_media_path("/7", None), None);
    }

    #[test]
    fn serves_ranges_of_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("clip.mp4");
        std::fs::write(&p, b"0123456789").unwrap();
        let full = serve_file(&p, None);
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.body().len(), 10);
        assert_eq!(full.headers()[header::CONTENT_TYPE], "video/mp4");
        assert_eq!(full.headers()[header::ACCEPT_RANGES], "bytes");
        assert_eq!(
            full.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            "*",
            "pdf.js fetches manuals from the interface's origin"
        );
        let part = serve_file(&p, Some("bytes=2-5"));
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.body().as_slice(), b"2345");
        assert_eq!(part.headers()[header::CONTENT_RANGE], "bytes 2-5/10");
        let bad = serve_file(&p, Some("bytes=50-"));
        assert_eq!(bad.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(
            serve_file(&tmp.path().join("none.mp4"), None).status(),
            StatusCode::NOT_FOUND
        );
    }
}
