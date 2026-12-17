use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::net::IpAddr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(500);

pub enum Message {
    /// `ip` is `None` when the first field of the line is not an IP address.
    Hit { site: String, ip: Option<String> },
    Error(String),
}

/// Follows new lines appended to the file, like `tail -F`; existing content is skipped.
pub fn spawn(path: PathBuf, file: File, tx: Sender<Message>) {
    thread::spawn(move || {
        if let Err(e) = follow(&path, file, &tx) {
            let _ = tx.send(Message::Error(format!("{}: {}", path.display(), e)));
        }
    });
}

fn follow(path: &Path, mut file: File, tx: &Sender<Message>) -> io::Result<()> {
    let site = site_name(path);
    let mut inode = file.metadata()?.ino();
    let mut position = file.seek(SeekFrom::End(0))?;
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    loop {
        let read = reader.read_until(b'\n', &mut line)?;
        if read > 0 {
            position += read as u64;
            if line.ends_with(b"\n") {
                if line.len() > 1 {
                    let hit = Message::Hit { site: site.clone(), ip: client_ip(&line) };
                    if tx.send(hit).is_err() {
                        return Ok(());
                    }
                }
                line.clear();
            }
            continue;
        }

        thread::sleep(POLL_INTERVAL);
        let metadata = match fs::metadata(path) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        if metadata.ino() != inode || metadata.len() < position {
            let file = File::open(path)?;
            inode = file.metadata()?.ino();
            reader = BufReader::new(file);
            position = 0;
            line.clear();
        }
    }
}

/// The file name without its `.log` extension, e.g. `/var/log/apache2/site.pt.log` -> `site.pt`.
fn site_name(path: &Path) -> String {
    let name = path.file_name().map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy());
    name.strip_suffix(".log").unwrap_or(&name).to_string()
}

/// The `%h` field, when it holds an IP address.
fn client_ip(line: &[u8]) -> Option<String> {
    let line = String::from_utf8_lossy(line);
    let field = line.split_whitespace().next()?;
    field.parse::<IpAddr>().ok()?;
    Some(field.to_string())
}

#[cfg(test)]
mod tests {
    use super::{client_ip, site_name};
    use std::path::Path;

    #[test]
    fn site_name_strips_directory_and_log_extension() {
        assert_eq!(site_name(Path::new("/var/log/apache2/www.site.pt.log")), "www.site.pt");
        assert_eq!(site_name(Path::new("site.com")), "site.com");
    }

    #[test]
    fn client_ip_reads_the_first_field() {
        assert_eq!(client_ip(b"1.2.3.4 - - [10/Dec/2026:10:00:00 +0000] \"GET / HTTP/1.1\" 200\n").as_deref(), Some("1.2.3.4"));
        assert_eq!(client_ip(b"2001:db8::1 - - [10/Dec/2026]\n").as_deref(), Some("2001:db8::1"));
        assert_eq!(client_ip(b"[Thu Dec 10 10:00:00 2026] [core:error] [client 1.2.3.4:555]\n"), None);
    }
}
