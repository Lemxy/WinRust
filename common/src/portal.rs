//! Captive portal: a campus or hotel Wi-Fi that lets the PC connect but sends every web request to a login page.
//! Shared by topbar (Wi-Fi panel) and rust-settings (Network page): a plain-HTTP probe finds the login page so the
//! connected network's card/row can offer it, the way Windows' own Wi-Fi flyout does.
use std::{
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

static PORTAL: Mutex<Option<String>> = Mutex::new(None);
static ASK: Mutex<Option<Instant>> = Mutex::new(None);
static UPDATE_STARTED: OnceLock<()> = OnceLock::new();
static WATCH_STARTED: OnceLock<()> = OnceLock::new();

/// Locks without panicking on a poisoned mutex: this runs on UI paint paths, and a probe thread dying must not
/// take the panel or the settings page down with it.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The login page found by the latest probe, if the network is behind a captive portal.
pub fn current() -> Option<String> {
    lock(&PORTAL).clone()
}

fn store(url: Option<String>) {
    *lock(&PORTAL) = url;
}

/// On-demand probe for the Wi-Fi panel: called while the panel paints. `offline` = connected but without internet.
/// Keeps the probe running for four seconds after the last call and returns the login page found so far; the probe
/// runs on its own thread so painting never waits on the network.
pub fn update(offline: bool) -> Option<String> {
    if !offline {
        // the connection is back: drop the stale sign-in link at once instead of leaving it up until the probe
        // thread notices nobody is asking any more
        *lock(&ASK) = None;
        store(None);
        return None;
    }
    *lock(&ASK) = Some(Instant::now());
    UPDATE_STARTED.get_or_init(|| {
        std::thread::spawn(|| loop {
            // stop probing once the panel has not asked for a few seconds (closed, or the network is fine again)
            let wanted = lock(&ASK).is_some_and(|t| t.elapsed() < Duration::from_secs(4));
            if wanted {
                store(probe());
            }
            std::thread::sleep(Duration::from_secs(2));
        });
    });
    current()
}

/// Background watch for a settings page: `offline` tells whether an adapter is up without internet. Probes every
/// five seconds while offline and clears the result once the connection is online again.
pub fn watch(offline: fn() -> bool) {
    if WATCH_STARTED.set(()).is_ok() {
        std::thread::spawn(move || loop {
            store(if offline() { probe() } else { None });
            std::thread::sleep(Duration::from_secs(5));
        });
    }
}

/// The login page a probe response points at, None when the internet answered directly (204, or Microsoft's own redirect).
fn parse(resp: &str) -> Option<String> {
    let code = resp.split_whitespace().nth(1).and_then(|c| c.parse::<u16>().ok());
    if let Some(loc) = header_location(resp) {
        return if loc.contains("microsoft.com") { None } else { Some(loc) };
    }
    match code {
        Some(204) => None,
        Some(200) if resp.contains("Microsoft Connect Test") => None,
        Some(200) => Some("http://www.msftconnecttest.com/redirect".into()), // the portal showed its page in place of the probe
        _ => None,
    }
}

/// The Location header of the response head (a portal page's body is not headers).
fn header_location(resp: &str) -> Option<String> {
    let head = resp.split("\r\n\r\n").next().unwrap_or(resp);
    for line in head.lines() {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("location") {
                let loc = v.trim().trim_matches('"');
                if (loc.starts_with("http://") || loc.starts_with("https://")) && loc.len() >= 10 && loc.chars().all(|c| c.is_ascii_graphic()) {
                    return Some(loc.to_string());
                }
            }
        }
    }
    None
}

/// One plain HTTP GET; None when the host cannot be reached at all.
fn http_get(host: &str, path: &str) -> Option<String> {
    let addr = (host, 80).to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: WinRust\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        match s.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.len() >= 8192 {
                    break;
                }
            }
        }
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Asks plain-HTTP probe addresses the way phones detect a captive portal; a redirect away from the probe or a page in
/// place of its expected answer is the login page.
fn probe() -> Option<String> {
    for (host, path) in [("connectivitycheck.gstatic.com", "/generate_204"), ("www.msftconnecttest.com", "/redirect")] {
        if let Some(resp) = http_get(host, path) {
            return parse(&resp);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn portal_redirect_is_the_login_page() {
        let resp = "HTTP/1.1 302 Found\r\nLocation: http://10.0.0.1:8080/portal/login?wlanuserip=1.2.3.4\r\n\r\n";
        assert_eq!(parse(resp).as_deref(), Some("http://10.0.0.1:8080/portal/login?wlanuserip=1.2.3.4"));
    }

    #[test]
    fn healthy_answers_have_no_portal() {
        assert_eq!(parse("HTTP/1.1 204 No Content\r\n\r\n"), None);
        assert_eq!(parse("HTTP/1.1 302 Moved Temporarily\r\nLocation: http://go.microsoft.com/fwlink/?LinkID=219472\r\n\r\n"), None);
        assert_eq!(parse("HTTP/1.1 200 OK\r\n\r\nMicrosoft Connect Test"), None);
    }

    #[test]
    fn a_page_in_place_of_the_probe_offers_the_probe_address() {
        assert_eq!(parse("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html>校园网登录</html>").as_deref(), Some("http://www.msftconnecttest.com/redirect"));
    }
}
