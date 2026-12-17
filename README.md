# traffic-viewer

A terminal view of live Apache traffic. It follows one or more access logs and shows, as bars, the requests per second of each site and of each client IP, so you can tell at a glance which site is busiest or which IP is hammering the server.

With `--max 10`:

```
 Sites   IPs   3 Sites  8.8 req/s  (average of the last 5s, full bar = 10 req/s, Tab to switch, q to quit)

www.alpha.pt                           5.0/s █████████████████████████
beta.com                               3.2/s █████████████████
beta.com.error                         0.6/s ███▍
```

## Usage

```
traffic-viewer [--max <req/s>] <file.log>...
```

```
traffic-viewer /var/log/apache2/*.log
traffic-viewer --max 20 /var/log/apache2/www.site.pt.log /var/log/apache2/shop.site.pt.log
```

| Option | Default | Meaning |
|---|---|---|
| `--max <req/s>` | `100` | Rate that fills a bar. Faster sites or IPs show a full bar and their real rate as a number. |

| Key | Action |
|---|---|
| `Tab` / `Shift+Tab` | Switch between the Sites and IPs panels |
| `q`, `Esc`, `Ctrl+C` | Quit |

The Apache logs in `/var/log/apache2` are usually only readable by `root` and the `adm` group, so run it with `sudo` or as a user in `adm`.

## Panels

**Sites**: one row per log file, with its requests per second. The busiest site is drawn in red.

**IPs**: one row per client IP, with its reverse DNS name in light grey and, on the line below in dark grey, the sites it requested in the last 60 seconds.

```
8.8.8.8 dns.google                     5.9/s ██████████████████████████████
  www.alpha.pt
10.0.0.1                               1.0/s █████▍
  www.alpha.pt
```

## How it counts

- **Live traffic only.** Each file is read from its end at startup, so existing lines are skipped. A rate is the average over the last 5 seconds, refreshed 4 times per second.
- **Site name.** Taken from the file name without `.log`: `/var/log/apache2/www.site.pt.log` is `www.site.pt`. Every non-empty line counts as one request, so passing an error log counts its lines as traffic too.
- **Client IP.** Taken from the first field of the line (`%h`). Lines whose first field is not an IP address, such as Apache error log lines, count for their site but not in the IPs panel.
- **Reverse DNS.** Looked up in the background through the system resolver, once per IP. Until the answer arrives, or when the IP has no PTR record, only the IP is shown.
- **Expiry.** A site or IP with no requests for 60 seconds leaves the list.
- **Log rotation.** When a file is renamed or truncated, it is reopened and followed from the start.

## Building

Rust 1.75 and Cargo:

```
cargo build --release
cargo test
```

The binary is written to `target/release/traffic-viewer`. A binary built on a newer distribution may need a newer glibc than the server has. For Debian 12 and 13 servers, build the package below instead.

## Debian package

```
./packaging/build-deb.sh
```

This builds the package in a Debian 12 container (Docker required) and writes it to `dist/`. The same `.deb` installs on Debian 12 and 13:

```
sudo apt install ./traffic-viewer_0.1.0_amd64.deb
```

To release a new version, update `version` in `Cargo.toml` and add an entry to `debian/changelog` (`dch -v 0.2.0`).

## License

[Beerware](LICENSE).
