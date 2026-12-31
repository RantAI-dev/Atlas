//! Gives a browser the console. Its files are read once, at the start, so an address is only ever looked up
//! in a list and never becomes the path of a file.

use std::collections::HashMap;
use std::path::Path;

use axum::body::{Body, Bytes};
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::header::{REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS};
use axum::http::{HeaderValue, Method, Uri};
use axum::response::{IntoResponse as _, Response};
use platform::AppError;

/// Nothing from another server, nothing written into the page, and no page of somebody else around it.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
    font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// The build puts a hash of the content into the names of the files here.
const NAMED_BY_CONTENT: &str = "/assets/";

#[derive(Debug, Default)]
pub(crate) struct Console {
    files: HashMap<String, File>,
}

#[derive(Debug)]
struct File {
    kind: &'static str,
    content: Bytes,
}

impl Console {
    /// Reads the folder that `bun run build` made. Without one there is only the API.
    pub(crate) fn read(folder: Option<&Path>) -> Result<Self, String> {
        let mut console = Self::default();
        let Some(folder) = folder else {
            return Ok(console);
        };
        console
            .add(folder, "/")
            .map_err(|error| format!("ATLAS_CONSOLE_DIR {}: {error}", folder.display()))?;
        if console.files.contains_key("/index.html") {
            Ok(console)
        } else {
            Err(format!(
                "ATLAS_CONSOLE_DIR {} has no index.html",
                folder.display()
            ))
        }
    }

    fn add(&mut self, folder: &Path, address: &str) -> std::io::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let address = format!("{address}{name}");
            if path.is_dir() {
                self.add(&path, &format!("{address}/"))?;
                continue;
            }
            let content = std::fs::read(&path)?.into();
            let kind = kind(&address);
            self.files.insert(address, File { kind, content });
        }
        Ok(())
    }

    /// The file at this address. Any other address is a screen of the console, which finds out itself which
    /// one; but not below the API, where a wrong address is an error.
    pub(crate) fn answer(&self, method: &Method, uri: &Uri) -> Response {
        let address = uri.path();
        let is_screen = !address.starts_with("/v1/") && !address.starts_with(NAMED_BY_CONTENT);
        let file = self.files.get(address);
        let file = file.or_else(|| self.files.get("/index.html").filter(|_| is_screen));
        let Some(file) = file.filter(|_| matches!(*method, Method::GET | Method::HEAD)) else {
            return AppError::not_found().into_response();
        };
        let keep = if address.starts_with(NAMED_BY_CONTENT) {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        let mut answer = Response::new(Body::from(file.content.clone()));
        let headers = [
            (CONTENT_TYPE, file.kind),
            (CACHE_CONTROL, keep),
            (CONTENT_SECURITY_POLICY, POLICY),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (REFERRER_POLICY, "same-origin"),
        ];
        for (name, value) in headers {
            answer
                .headers_mut()
                .insert(name, HeaderValue::from_static(value));
        }
        answer
    }
}

fn kind(address: &str) -> &'static str {
    match address.rsplit_once('.').map(|(_, end)| end) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console() -> Console {
        let file = |address: &str, content: &'static str| {
            let content = Bytes::from_static(content.as_bytes());
            (
                address.to_owned(),
                File {
                    kind: kind(address),
                    content,
                },
            )
        };
        Console {
            files: HashMap::from([
                file("/index.html", "<!doctype html>"),
                file("/assets/main-1a2b.js", "start()"),
            ]),
        }
    }

    fn get(address: &str) -> (u16, String, String) {
        let answer = console().answer(&Method::GET, &address.parse().unwrap());
        let header = |name| {
            let value = answer.headers().get(name);
            value.map_or_else(String::new, |value| value.to_str().unwrap().to_owned())
        };
        (
            answer.status().as_u16(),
            header(CONTENT_TYPE),
            header(CACHE_CONTROL),
        )
    }

    #[test]
    fn an_address_is_a_file_or_a_screen_or_an_error() {
        let page = (
            200,
            "text/html; charset=utf-8".to_owned(),
            "no-cache".to_owned(),
        );
        assert_eq!(get("/"), page);
        assert_eq!(get("/virtual-machines/1?tab=usage"), page);
        assert_eq!(get("/../../etc/passwd"), page);
        let (status, kind, keep) = get("/assets/main-1a2b.js");
        assert_eq!(
            (status, kind.as_str()),
            (200, "text/javascript; charset=utf-8")
        );
        assert!(keep.contains("immutable"));
        // A file of the build before this one must not turn into a page.
        assert_eq!(get("/assets/main-0000.js").0, 404);
        assert_eq!(get("/v1/nothing").0, 404);
        let posted = console().answer(&Method::POST, &Uri::from_static("/"));
        assert_eq!(posted.status(), 404);
    }

    #[test]
    fn the_page_may_load_nothing_from_elsewhere() {
        let answer = console().answer(&Method::GET, &Uri::from_static("/"));
        let policy = answer.headers()[CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert!(policy.starts_with("default-src 'none';"), "{policy}");
        assert!(!policy.contains("unsafe"), "{policy}");
    }

    #[test]
    fn a_folder_that_is_no_console_stops_the_start() {
        assert!(Console::read(None).unwrap().files.is_empty());
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let error = Console::read(Some(here)).unwrap_err();
        assert!(error.contains("no index.html"), "{error}");
        let error = Console::read(Some(&here.join("nothing"))).unwrap_err();
        assert!(error.contains("ATLAS_CONSOLE_DIR"), "{error}");
    }
}
