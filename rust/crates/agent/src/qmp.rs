//! Asks QEMU, over `qmp.sock`, whether it is running. Half a second at most for each VM: all of
//! them are asked at the same time, and the slowest holds up the look at the others.
//!
//! QEMU is not trusted: the VM's folder is writable by its process, so the socket must be a
//! socket and not a symbolic link, a line longer than 1 MiB is an error, events are skipped,
//! and nothing is believed beyond the `status` of `query-status`.

use std::path::Path;
use std::time::Duration;

use std::os::unix::fs::FileTypeExt;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

const TIMEOUT: Duration = Duration::from_millis(500);
const MAX_LINE: usize = 1024 * 1024;

/// `None`: it did not answer, which says nothing about the VM.
pub(crate) async fn query_running(path: &Path) -> Option<bool> {
    query_within(path, TIMEOUT).await
}

async fn query_within(path: &Path, timeout: Duration) -> Option<bool> {
    let is_socket =
        std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_socket());
    if !is_socket {
        return None;
    }
    let answer = tokio::time::timeout(timeout, exchange(path)).await.ok()?;
    answer
        .inspect_err(|error| tracing::debug!(error, "qmp did not answer"))
        .ok()
}

async fn exchange(path: &Path) -> Result<bool, String> {
    let stream = UnixStream::connect(path)
        .await
        .map_err(|error| format!("connect {}: {error}", path.display()))?;
    let (read_half, mut write_half) = stream.into_split();
    let mut lines = Lines::new(BufReader::new(read_half));
    let _greeting = lines.next().await?;
    send(&mut write_half, "{\"execute\":\"qmp_capabilities\"}\n").await?;
    lines.next_return().await?;
    send(&mut write_half, "{\"execute\":\"query-status\"}\n").await?;
    let status = lines.next_status().await?;
    Ok(status == "running")
}

async fn send(writer: &mut tokio::net::unix::OwnedWriteHalf, line: &str) -> Result<(), String> {
    writer
        .write_all(line.as_bytes())
        .await
        .map_err(|error| format!("write to qmp: {error}"))?;
    writer
        .flush()
        .await
        .map_err(|error| format!("write to qmp: {error}"))
}

/// Lines of at most [`MAX_LINE`] bytes; a longer line is an error, however fast it arrives.
struct Lines {
    inner: BufReader<tokio::net::unix::OwnedReadHalf>,
    buffered: Vec<u8>,
}

impl Lines {
    fn new(inner: BufReader<tokio::net::unix::OwnedReadHalf>) -> Self {
        Self {
            inner,
            buffered: Vec::new(),
        }
    }

    async fn next(&mut self) -> Result<String, String> {
        loop {
            if let Some(end) = self.buffered.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.buffered.drain(..=end).collect();
                return Ok(String::from_utf8_lossy(&line).into_owned());
            }
            if self.buffered.len() > MAX_LINE {
                return Err("a qmp line is longer than 1 MiB".to_owned());
            }
            let chunk = self
                .inner
                .fill_buf()
                .await
                .map_err(|error| format!("read from qmp: {error}"))?;
            if chunk.is_empty() {
                return Err("qmp closed the connection".to_owned());
            }
            let chunk: Vec<u8> = chunk.to_vec();
            let count = chunk.len();
            self.buffered.extend_from_slice(&chunk);
            self.inner.consume(count);
        }
    }

    /// The next non-event message that carries a `return`, skipping event lines.
    async fn next_return(&mut self) -> Result<serde_json::Value, String> {
        loop {
            let line = self.next().await?;
            let value: serde_json::Value = serde_json::from_str(line.trim())
                .map_err(|error| format!("qmp answered nonsense: {error}"))?;
            if value.get("event").is_some() {
                continue;
            }
            if let Some(error) = value.get("error") {
                return Err(format!("qmp answered an error: {error}"));
            }
            if let Some(returned) = value.get("return") {
                return Ok(returned.clone());
            }
        }
    }

    async fn next_status(&mut self) -> Result<String, String> {
        let returned = self.next_return().await?;
        returned
            .get("status")
            .and_then(serde_json::Value::as_str)
            .map(ToOwned::to_owned)
            .ok_or_else(|| "qmp gave no status".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use std::path::PathBuf;
    use tokio::net::UnixListener;

    const GREETING: &str =
        "{\"QMP\":{\"version\":{\"qemu\":{\"major\":10},\"package\":\"\"},\"capabilities\":[]}}\n";

    async fn serve<F, Fut>(handler: F) -> (TempDir, PathBuf, tokio::task::JoinHandle<()>)
    where
        F: Fn(UnixStream) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        let dir = TempDir::new("qmp");
        let path = dir.path().join("qmp.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let task = tokio::spawn(async move {
            if let Ok((stream, _)) = listener.accept().await {
                handler(stream).await;
            }
        });
        (dir, path, task)
    }

    async fn answer(stream: UnixStream, status: &str) {
        let (reader, mut writer) = stream.into_split();
        let mut lines = Lines::new(BufReader::new(reader));
        writer.write_all(GREETING.as_bytes()).await.unwrap();
        let _ = lines.next().await.unwrap();
        writer.write_all(b"{\"event\":\"RESET\"}\n").await.unwrap();
        writer.write_all(b"{\"return\":{}}\n").await.unwrap();
        let _ = lines.next().await.unwrap();
        writer.write_all(b"{\"event\":\"STOP\"}\n").await.unwrap();
        let reply = format!("{{\"return\":{{\"status\":\"{status}\",\"running\":true}}}}\n");
        writer.write_all(reply.as_bytes()).await.unwrap();
    }

    #[tokio::test]
    async fn running_is_running() {
        let (_dir, path, task) = serve(|s| answer(s, "running")).await;
        assert_eq!(
            query_within(&path, Duration::from_secs(2)).await,
            Some(true)
        );
        task.abort();
    }

    #[tokio::test]
    async fn paused_is_not_running() {
        let (_dir, path, task) = serve(|s| answer(s, "paused")).await;
        assert_eq!(
            query_within(&path, Duration::from_secs(2)).await,
            Some(false)
        );
        task.abort();
    }

    #[tokio::test]
    async fn nonsense_is_no_answer() {
        let (_dir, path, task) = serve(|mut s| async move {
            s.write_all(b"hello there\n").await.ok();
        })
        .await;
        assert_eq!(query_within(&path, Duration::from_secs(2)).await, None);
        task.abort();
    }

    #[tokio::test]
    async fn silence_times_out() {
        let (_dir, path, task) = serve(|s| async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            drop(s);
        })
        .await;
        let started = std::time::Instant::now();
        assert_eq!(query_within(&path, Duration::from_millis(200)).await, None);
        assert!(started.elapsed() < Duration::from_secs(1));
        task.abort();
    }

    async fn flood(mut stream: UnixStream) {
        let chunk = vec![b'a'; 8192];
        for _ in 0..512 {
            if stream.write_all(&chunk).await.is_err() {
                break;
            }
        }
    }

    #[tokio::test]
    async fn a_line_without_end_fails_on_length_not_on_the_timeout() {
        let (_dir, path, task) = serve(flood).await;
        let started = std::time::Instant::now();
        assert_eq!(query_within(&path, Duration::from_secs(10)).await, None);
        // 4 MiB arrive at once on a local socket; the 1 MiB bound must cut in well before 10s.
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        task.abort();
    }

    #[tokio::test]
    async fn a_symlink_to_a_socket_is_not_followed() {
        let (_dir, path, task) = serve(|s| answer(s, "running")).await;
        let link = path.with_file_name("link.sock");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert_eq!(query_within(&link, Duration::from_secs(2)).await, None);
        task.abort();
    }
}
