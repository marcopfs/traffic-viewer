use std::collections::HashMap;
use std::ffi::CStr;
use std::mem;
use std::net::IpAddr;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

const WORKERS: usize = 8;
const MAX_HOST_LENGTH: usize = 1025;

/// Reverse DNS lookups on background threads; names are cached per IP.
pub struct Resolver {
    /// `None` while the lookup is pending or when the IP has no name.
    names: HashMap<String, Option<String>>,
    requests: Sender<String>,
    results: Receiver<(String, Option<String>)>,
}

impl Resolver {
    pub fn new() -> Self {
        let (requests, pending) = mpsc::channel::<String>();
        let (done, results) = mpsc::channel();
        let pending = Arc::new(Mutex::new(pending));
        for _ in 0..WORKERS {
            let pending = Arc::clone(&pending);
            let done = done.clone();
            thread::spawn(move || loop {
                let request = match pending.lock() {
                    Ok(pending) => pending.recv(),
                    Err(_) => return,
                };
                let Ok(ip) = request else { return };
                let name = ip.parse().ok().and_then(reverse_lookup);
                if done.send((ip, name)).is_err() {
                    return;
                }
            });
        }
        Resolver { names: HashMap::new(), requests, results }
    }

    pub fn request(&mut self, ip: &str) {
        if !self.names.contains_key(ip) {
            self.names.insert(ip.to_string(), None);
            let _ = self.requests.send(ip.to_string());
        }
    }

    pub fn collect(&mut self) {
        for (ip, name) in self.results.try_iter() {
            self.names.insert(ip, name);
        }
    }

    pub fn hostname(&self, ip: &str) -> Option<&str> {
        self.names.get(ip)?.as_deref()
    }

    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.names.retain(|ip, _| keep(ip));
    }
}

fn reverse_lookup(ip: IpAddr) -> Option<String> {
    let mut host = [0 as libc::c_char; MAX_HOST_LENGTH];
    // SAFETY: the sockaddr structs are zero-initialised and fully set up for their family,
    // and `host` is a writable buffer of the length given to getnameinfo.
    let result = unsafe {
        match ip {
            IpAddr::V4(ip) => {
                let mut address: libc::sockaddr_in = mem::zeroed();
                address.sin_family = libc::AF_INET as libc::sa_family_t;
                address.sin_addr.s_addr = u32::from_ne_bytes(ip.octets());
                name_info(&address, &mut host)
            }
            IpAddr::V6(ip) => {
                let mut address: libc::sockaddr_in6 = mem::zeroed();
                address.sin6_family = libc::AF_INET6 as libc::sa_family_t;
                address.sin6_addr.s6_addr = ip.octets();
                name_info(&address, &mut host)
            }
        }
    };
    if result != 0 {
        return None;
    }
    // SAFETY: on success getnameinfo writes a NUL-terminated string into `host`.
    let name = unsafe { CStr::from_ptr(host.as_ptr()) };
    Some(name.to_string_lossy().into_owned())
}

/// # Safety
/// `address` must be a fully initialised `sockaddr_in` or `sockaddr_in6`.
unsafe fn name_info<T>(address: &T, host: &mut [libc::c_char]) -> libc::c_int {
    libc::getnameinfo(
        address as *const T as *const libc::sockaddr,
        mem::size_of::<T>() as libc::socklen_t,
        host.as_mut_ptr(),
        host.len() as libc::socklen_t,
        ptr::null_mut(),
        0,
        libc::NI_NAMEREQD,
    )
}

#[cfg(test)]
mod tests {
    use super::reverse_lookup;

    #[test]
    fn resolves_loopback() {
        assert!(reverse_lookup("127.0.0.1".parse().unwrap()).is_some());
    }
}
