// Pace encrypted download bytes without terminating TLS or restarting yt-dlp.
// Each worker owns a loopback CONNECT listener. All sockets of a task share one
// credit balance, so extra fragments cannot multiply its share.
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Clone)]
pub(super) struct Governor(Arc<Mutex<Budget>>);

struct Flow {
    credit: f64,
    last: Instant,
}

struct Budget {
    rate: f64,
    priority: Option<u64>,
    flows: HashMap<u64, Flow>,
    tick: Instant,
    total: f64,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            rate: 0.,
            priority: None,
            flows: HashMap::new(),
            tick: Instant::now(),
            total: 0.,
        }
    }
}

impl Budget {
    fn allocate(&mut self, id: u64, count: usize, now: Instant) -> usize {
        if self.rate == 0. {
            return count;
        }
        let elapsed = now.duration_since(self.tick).as_secs_f64().min(0.08);
        self.tick = now;
        self.flows
            .retain(|_, flow| now.duration_since(flow.last) < Duration::from_millis(180));
        self.flows
            .entry(id)
            .or_insert(Flow {
                credit: 0.,
                last: now,
            })
            .last = now;
        let weight = self.flows.len()
            + usize::from(self.priority.is_some_and(|p| self.flows.contains_key(&p)));
        self.total = (self.total + self.rate * elapsed).min(self.rate * 0.08);
        for (&key, flow) in &mut self.flows {
            let share =
                self.rate * if Some(key) == self.priority { 2. } else { 1. } / weight as f64;
            flow.credit = (flow.credit + share * elapsed).min(share * 0.08);
        }
        let flow = self.flows.get_mut(&id).unwrap();
        let n = count.min(flow.credit.min(self.total) as usize);
        self.total -= n as f64;
        flow.credit -= n as f64;
        n
    }
}

impl Governor {
    #[cfg(test)]
    pub(super) fn allocation(&self) -> (u32, Option<u64>) {
        let budget = self.0.lock().unwrap();
        (budget.rate as u32, budget.priority)
    }
    pub(super) fn configure(&self, rate: u32, priority: Option<u64>) {
        let mut state = self.0.lock().unwrap();
        // A priority change adjusts weights on the next allocation without
        // throwing away the global credit or restarting any existing socket.
        state.priority = priority;
        if state.rate != rate as f64 {
            state.rate = rate as f64;
            state.total = 0.;
            state.tick = Instant::now();
            for flow in state.flows.values_mut() {
                flow.credit = 0.;
            }
        }
    }

    fn transfer(
        &self,
        id: u64,
        reader: &mut impl Read,
        writer: &mut impl Write,
        stop: &AtomicBool,
    ) -> io::Result<()> {
        let mut buf = [0u8; 32768];
        while !stop.load(Ordering::Acquire) {
            let size = reader.read(&mut buf)?;
            if size == 0 {
                break;
            }
            let mut sent = 0;
            while sent < size && !stop.load(Ordering::Acquire) {
                let n = self
                    .0
                    .lock()
                    .unwrap()
                    .allocate(id, size - sent, Instant::now());
                if n == 0 {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
                writer.write_all(&buf[sent..sent + n])?;
                sent += n;
            }
        }
        Ok(())
    }

    pub(super) fn listen(&self, id: u64) -> io::Result<Relay> {
        let socket = TcpListener::bind(("127.0.0.1", 0))?;
        let address = socket.local_addr()?;
        let url = format!("http://{address}");
        let closed = Arc::new(AtomicBool::new(false));
        let stop = closed.clone();
        let governor = self.clone();
        thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                match socket.accept() {
                    Ok((client, _)) => {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                        let shared = governor.clone();
                        let done = stop.clone();
                        thread::spawn(move || {
                            let _ = tunnel(client, id, shared, done);
                        });
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        Ok(Relay {
            url,
            closed,
            address,
        })
    }
}

pub(super) struct Relay {
    pub(super) url: String,
    address: std::net::SocketAddr,
    closed: Arc<AtomicBool>,
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        // Wake accept immediately without periodically polling every worker.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(100));
    }
}

fn destination(header: &str) -> Option<&str> {
    let mut parts = header.lines().next()?.split_ascii_whitespace();
    if parts.next()? != "CONNECT" {
        return None;
    }
    let host = parts.next()?.strip_suffix(":443")?;
    if !host
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.'))
    {
        return None;
    }
    [
        "youtube.com",
        "youtube-nocookie.com",
        "youtu.be",
        "googlevideo.com",
        "ggpht.com",
        "ytimg.com",
        "googleapis.com",
        "googleusercontent.com",
        "google.com",
        "gstatic.com",
    ]
    .iter()
    .any(|d| host == *d || host.strip_suffix(d).is_some_and(|s| s.ends_with('.')))
    .then_some(host)
}

fn tunnel(
    mut client: TcpStream,
    id: u64,
    governor: Governor,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    client.set_nonblocking(false)?;
    client.set_read_timeout(Some(Duration::from_secs(8)))?;
    let mut header = Vec::new();
    while header.len() < 8192 && !header.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        client.read_exact(&mut byte)?;
        header.push(byte[0]);
    }
    if !header.ends_with(b"\r\n\r\n") || stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let host = std::str::from_utf8(&header).ok().and_then(destination);
    let Some(host) = host else {
        return client.write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n");
    };
    let mut server = (host, 443)
        .to_socket_addrs()?
        .filter(|a| match a.ip() {
            std::net::IpAddr::V4(v) => {
                !v.is_loopback() && !v.is_private() && !v.is_link_local() && !v.is_unspecified()
            }
            std::net::IpAddr::V6(v) => {
                !v.is_loopback()
                    && !v.is_unspecified()
                    && !v.is_unique_local()
                    && !v.is_unicast_link_local()
                    && v.to_ipv4_mapped().is_none()
            }
        })
        .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(6)).ok())
        .ok_or_else(|| io::Error::other("Conexão HTTPS indisponível"))?;
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
    client.set_read_timeout(None)?;
    client.set_nodelay(true)?;
    server.set_read_timeout(Some(Duration::from_secs(90)))?;
    let mut input = client.try_clone()?;
    let mut output = server.try_clone()?;
    thread::spawn(move || {
        let _ = io::copy(&mut input, &mut output);
        let _ = output.shutdown(Shutdown::Both);
    });
    let result = governor.transfer(id, &mut server, &mut client, &stop);
    let _ = client.shutdown(Shutdown::Both);
    let _ = server.shutdown(Shutdown::Both);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_megabit_and_live_priority() {
        let g = Governor::default();
        g.configure(125000, None);
        let mut now = Instant::now();
        let run = |now: &mut Instant, n: usize| {
            let mut sums = vec![0; n];
            let mut state = g.0.lock().unwrap();
            for _ in 0..100 {
                for (i, sum) in sums.iter_mut().enumerate() {
                    *sum += state.allocate(i as u64, 65536, *now);
                }
                *now += Duration::from_millis(10);
            }
            sums
        };
        run(&mut now, 4);
        assert_eq!(run(&mut now, 4), [31250; 4]);
        g.configure(125000, Some(2));
        run(&mut now, 4);
        assert_eq!(run(&mut now, 4), [25000, 25000, 50000, 25000]);
        run(&mut now, 1);
        assert_eq!(run(&mut now, 1), [125000]);
    }
    #[test]
    fn restrict_https_destinations() {
        assert!(destination("CONNECT rr1.googlevideo.com:443 HTTP/1.1").is_some());
        for host in [
            "badgooglevideo.com:443",
            "youtube.com:80",
            "127.0.0.1:443",
            "youtube.com.evil.org:443",
        ] {
            assert!(destination(&format!("CONNECT {host} HTTP/1.1")).is_none());
        }
    }
    #[test]
    fn transfer_paces_real_bytes() {
        let g = Governor::default();
        g.configure(125000, None);
        let stop = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let handles: Vec<_> = (0..4)
            .map(|i| {
                let stop = stop.clone();
                let g = g.clone();
                thread::spawn(move || {
                    let mut result = Vec::new();
                    g.transfer(i, &mut &[42u8; 31250][..], &mut result, &stop)
                        .unwrap();
                    assert_eq!(result.len(), 31250);
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert!(start.elapsed() >= Duration::from_millis(950));
    }
}
