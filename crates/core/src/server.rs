//! The sockets: DNS (53), plain HTTP (80), the DS's old HTTPS (443) and the online login (27900, 29900 and 29901).
use crate::cert::ServerIdentity;
use crate::dns;
use crate::presence::{Board, Conversation, Logins, Search};
use crate::ssl3::Ssl3Stream;
use crate::wfc::{respond, PostOffice, Request, Step, StepKind};
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{broadcast, Semaphore};
use tokio::task::JoinSet;

const MAX_REQUEST: usize = 64 * 1024;
const PATIENCE: Duration = Duration::from_secs(30);
/// Far more than a handful of DS consoles need; stops a misbehaving device from using up memory.
const MAX_CONNECTIONS: usize = 64;
/// While someone is choosing what to trade, their DS may be silent for long.
const ONLINE_PATIENCE: Duration = Duration::from_secs(600);

type Steps = broadcast::Sender<(IpAddr, Step)>;
/// The last name each DS looked up, to know which server it thinks it is connecting to.
type LastNames = Arc<Mutex<HashMap<IpAddr, String>>>;

pub struct Config {
    /// This computer's address on the network the DS uses.
    pub ip: Ipv4Addr,
    pub dns_port: u16,
    pub http_port: u16,
    pub https_port: u16,
    pub available_port: u16,
    pub presence_port: u16,
    pub search_port: u16,
    /// Without one, only the connection test can work: the login is encrypted.
    pub identity: Option<ServerIdentity>,
}

impl Config {
    pub fn new(ip: Ipv4Addr) -> Self {
        Config {
            ip,
            dns_port: 53,
            http_port: 80,
            https_port: 443,
            available_port: 27900,
            presence_port: 29900,
            search_port: 29901,
            identity: None,
        }
    }
}

/// Runs until dropped.
pub struct Server {
    pub office: PostOffice,
    pub dns: SocketAddr,
    pub http: SocketAddr,
    pub https: Option<SocketAddr>,
    pub available: Option<SocketAddr>,
    pub presence: Option<SocketAddr>,
    pub search: Option<SocketAddr>,
    /// What won't work although the server runs.
    pub warnings: Vec<String>,
    steps: Steps,
    _tasks: JoinSet<()>,
}

fn explain(port: u16, what: &str, e: io::Error) -> String {
    let why = match e.kind() {
        io::ErrorKind::AddrInUse => "another program is already using it",
        io::ErrorKind::PermissionDenied => "the system won't allow it",
        io::ErrorKind::AddrNotAvailable => "this computer doesn't have that network address any more",
        _ => return format!("Can't open port {port} ({what}): {e}"),
    };
    format!("Can't open port {port} ({what}): {why}.")
}

impl Server {
    pub async fn start(config: Config, office: PostOffice) -> Result<Server, String> {
        // macOS lets a normal user open low ports only on every network at once.
        let on = |port: u16| match port {
            1..1024 if cfg!(target_os = "macos") => Ipv4Addr::UNSPECIFIED,
            _ => config.ip,
        };
        let (dns_port, http_port, https_port) = (config.dns_port, config.http_port, config.https_port);
        let (udp, dns_tcp) = bind_dns(on(dns_port), dns_port).await.map_err(|e| explain(dns_port, "DNS", e))?;
        let http = TcpListener::bind((on(http_port), http_port)).await.map_err(|e| explain(http_port, "web", e))?;
        let https = match config.identity {
            Some(id) => {
                let l = TcpListener::bind((on(https_port), https_port)).await.map_err(|e| explain(https_port, "login", e))?;
                Some((l, Arc::new(id)))
            }
            None => None,
        };
        // Gifts for Diamond to SoulSilver work without these.
        let mut warnings = Vec::new();
        let mut warn = |port, e| {
            warnings.push(format!("{} Trading and the games Black and White won't work.", explain(port, "online login", e)))
        };
        let (available_port, presence_port) = (config.available_port, config.presence_port);
        let available = UdpSocket::bind((on(available_port), available_port)).await.map_err(|e| warn(available_port, e)).ok();
        let presence = TcpListener::bind((on(presence_port), presence_port)).await.map_err(|e| warn(presence_port, e)).ok();
        let search_port = config.search_port;
        let friends = TcpListener::bind((on(search_port), search_port)).await.map_err(|e| warn(search_port, e)).ok();
        // "Every network" isn't an address anyone can connect to.
        let address = |a: io::Result<SocketAddr>| a.map(|a| SocketAddr::from((config.ip, a.port()))).map_err(|e| e.to_string());
        let (steps, _) = broadcast::channel(2048);
        let mut server = Server {
            office: office.clone(),
            dns: address(udp.local_addr())?,
            http: address(http.local_addr())?,
            https: https.as_ref().map(|(l, _)| address(l.local_addr())).transpose()?,
            available: available.as_ref().and_then(|s| address(s.local_addr()).ok()),
            presence: presence.as_ref().and_then(|s| address(s.local_addr()).ok()),
            search: friends.as_ref().and_then(|s| address(s.local_addr()).ok()),
            warnings,
            steps: steps.clone(),
            _tasks: JoinSet::new(),
        };
        let names = LastNames::default();
        server._tasks.spawn(serve_dns(udp, config.ip, names.clone(), steps.clone()));
        server._tasks.spawn(serve_dns_tcp(dns_tcp, config.ip));
        if let Some(socket) = available {
            server._tasks.spawn(serve_available(socket, steps.clone()));
        }
        if let Some(listener) = friends {
            let steps = steps.clone();
            server._tasks.spawn(serve(listener, PATIENCE, move |stream, from| search(stream, from, steps.clone())));
        }
        if let Some(listener) = presence {
            let (logins, steps) = (office.logins.clone(), steps.clone());
            let talk = move |stream, from| converse(stream, from, logins.clone(), steps.clone());
            server._tasks.spawn(serve(listener, ONLINE_PATIENCE, talk));
        }
        let secure = https.map(|(listener, id)| (listener, Door { office: office.clone(), steps: steps.clone(), lock: Some((id, names)) }));
        for (listener, door) in [Some((http, Door { office, steps, lock: None })), secure].into_iter().flatten() {
            server._tasks.spawn(serve(listener, PATIENCE, move |stream, from| door.clone().answer(stream, from)));
        }
        Ok(server)
    }

    /// Every step each DS takes from now on.
    pub fn watch(&self) -> broadcast::Receiver<(IpAddr, Step)> {
        self.steps.subscribe()
    }
}

async fn serve_dns(socket: UdpSocket, ip: Ipv4Addr, names: LastNames, steps: Steps) {
    let mut buffer = [0u8; 1500];
    loop {
        // Windows reports "the last reply couldn't be delivered" as a receive error: carry on.
        let Ok((n, from)) = socket.recv_from(&mut buffer).await else {
            tokio::time::sleep(Duration::from_millis(5)).await;
            continue;
        };
        if let Some((name, reply)) = dns::answer(&buffer[..n], ip) {
            // Only these are asked for something over an encrypted connection.
            if ["nas.", "dls1.", "pkvldtprod."].iter().any(|n| name.starts_with(n)) {
                let mut names = names.lock().unwrap();
                if names.len() > 500 {
                    names.clear();
                }
                names.insert(from.ip(), name.clone());
            }
            let _ = socket.send_to(&reply, from).await;
            if reply[3] == 0x80 {
                let _ = steps.send((from.ip(), Step { kind: StepKind::Dns, ok: true, detail: name, game: None }));
            }
        }
    }
}

/// The rarely used other way to ask DNS: each message is preceded by its length.
/// DNS needs the same port number twice, for UDP and TCP. When any port will do (0), the system's own picks aren't
/// used: Windows sets blocks of a hundred aside among them, some for UDP and some for TCP, and picks one after another.
async fn bind_dns(ip: Ipv4Addr, port: u16) -> io::Result<(UdpSocket, TcpListener)> {
    let both = |port| async move { Ok((UdpSocket::bind((ip, port)).await?, TcpListener::bind((ip, port)).await?)) };
    if port != 0 {
        return both(port).await;
    }
    for _ in 0..50 {
        if let Ok(bound) = both(rand::random::<u16>() % 25_000 + 20_000).await {
            return Ok(bound);
        }
    }
    Err(io::ErrorKind::AddrInUse.into())
}

async fn serve_dns_tcp(listener: TcpListener, ip: Ipv4Addr) {
    let mut connections = JoinSet::new();
    loop {
        while connections.try_join_next().is_some() {}
        let Ok((mut stream, _)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        if connections.len() >= MAX_CONNECTIONS {
            continue;
        }
        connections.spawn(tokio::time::timeout(PATIENCE, async move {
            while let Ok(len) = stream.read_u16().await {
                let mut query = vec![0; len as usize];
                if stream.read_exact(&mut query).await.is_err() {
                    return;
                }
                let Some((_, reply)) = dns::answer(&query, ip) else { return };
                let message = [&(reply.len() as u16).to_be_bytes()[..], &reply].concat();
                if stream.write_all(&message).await.is_err() {
                    return;
                }
            }
        }));
    }
}

async fn serve_available(socket: UdpSocket, steps: Steps) {
    let mut board = Board::default();
    let mut buffer = [0u8; 2048];
    loop {
        match socket.recv_from(&mut buffer).await {
            Ok((n, from)) => {
                if let Some((reply, what)) = board.hear(&buffer[..n], from) {
                    let _ = steps.send((from.ip(), note(what)));
                    let _ = socket.send_to(&reply, from).await;
                }
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    }
}

async fn search(mut stream: TcpStream, from: IpAddr, steps: Steps) {
    let mut search = Search::default();
    let mut buffer = [0u8; 2048];
    while let Ok(n @ 1..) = stream.read(&mut buffer).await {
        let turn = search.hear(&buffer[..n]);
        for command in &turn.heard {
            let _ = steps.send((from, note(command)));
        }
        if stream.write_all(&turn.reply).await.is_err() || turn.hang_up {
            break;
        }
    }
    let _ = stream.shutdown().await;
}

/// Takes in callers, each for a limited time.
async fn serve<F, W>(listener: TcpListener, patience: Duration, answer: F)
where
    F: Fn(TcpStream, IpAddr) -> W,
    W: std::future::Future<Output = ()> + Send + 'static,
{
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut connections = JoinSet::new(); // dropped with this task, which hangs up on everyone
    loop {
        while connections.try_join_next().is_some() {}
        let Ok(slot) = slots.clone().acquire_owned().await else { return };
        let Ok((stream, from)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        let work = tokio::time::timeout(patience, answer(stream, from.ip()));
        connections.spawn(async move {
            let _slot = slot;
            let _ = work.await;
        });
    }
}

fn note(what: &str) -> Step {
    Step { kind: StepKind::Online, ok: true, detail: what.into(), game: None }
}

async fn converse(mut stream: TcpStream, from: IpAddr, logins: Logins, steps: Steps) {
    let mut talk = Conversation::new(logins);
    let mut buffer = [0u8; 2048];
    if stream.write_all(&talk.greeting()).await.is_err() {
        return;
    }
    let mut shown = false;
    while let Ok(n @ 1..) = stream.read(&mut buffer).await {
        let turn = talk.hear(&buffer[..n]);
        for command in &turn.heard {
            let _ = steps.send((from, note(command)));
        }
        if let Some(step) = turn.step.filter(|s| !s.ok || !shown) {
            shown = true;
            let _ = steps.send((from, step));
        }
        if stream.write_all(&turn.reply).await.is_err() || turn.hang_up {
            break;
        }
    }
    let _ = steps.send((from, note("end")));
    if let Some(step) = talk.over() {
        let _ = steps.send((from, step));
    }
    let _ = stream.shutdown().await;
}

/// Where web requests come in.
#[derive(Clone)]
struct Door {
    office: PostOffice,
    steps: Steps,
    lock: Option<(Arc<ServerIdentity>, LastNames)>,
}

impl Door {
    async fn answer(self, stream: TcpStream, from: IpAddr) {
        let result = match &self.lock {
            None => self.answer_plain(stream).await,
            Some((id, names)) => {
                let host = names.lock().unwrap().get(&from).cloned().unwrap_or_default();
                self.answer_encrypted(stream, id, &host).await
            }
        };
        let step = result.unwrap_or_else(|e| Some(Step { kind: StepKind::Login, ok: false, detail: e.to_string(), game: None }));
        if let Some(step) = step {
            let _ = self.steps.send((from, step));
        }
    }

    async fn answer_plain(&self, mut stream: TcpStream) -> io::Result<Option<Step>> {
        let mut received = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let n = match stream.read(&mut buffer).await {
                Ok(0) | Err(_) => return Ok(None), // hung up before asking anything
                Ok(n) => n,
            };
            received.extend(&buffer[..n]);
            if let Some(request) = parse_request(&received)? {
                let (response, step) = self.respond(request).await;
                stream.write_all(&response).await?;
                let _ = stream.shutdown().await;
                return Ok(step);
            }
        }
    }

    async fn answer_encrypted(&self, stream: TcpStream, id: &ServerIdentity, host: &str) -> io::Result<Option<Step>> {
        let mut stream = Ssl3Stream::accept(stream, id, host).await?;
        let mut received = Vec::new();
        while let Some(data) = stream.read().await? {
            received.extend(data);
            if let Some(request) = parse_request(&received)? {
                let (response, step) = self.respond(request).await;
                stream.write(&response).await?;
                stream.close().await;
                return Ok(step);
            }
        }
        Ok(None)
    }

    /// Answering can include saving a Pokémon to disk, which other callers shouldn't have to wait for.
    async fn respond(&self, request: Request) -> (Vec<u8>, Option<Step>) {
        let office = self.office.clone();
        let work = move || {
            let (response, step) = respond(&request, &office);
            (response.to_bytes(), step)
        };
        tokio::task::spawn_blocking(work).await.unwrap_or_default()
    }
}

/// `None` until the whole request has arrived.
fn parse_request(data: &[u8]) -> io::Result<Option<Request>> {
    let invalid = |why| io::Error::new(io::ErrorKind::InvalidData, why);
    if data.len() > MAX_REQUEST {
        return Err(invalid("the request is too long"));
    }
    let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") else { return Ok(None) };
    let head = String::from_utf8_lossy(&data[..end]);
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(path)) = (first.next(), first.next()) else { return Err(invalid("not a web request")) };
    let length = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map_or(Ok(0), |(_, v)| v.trim().parse::<usize>())
        .map_err(|_| invalid("not a web request"))?;
    if length > MAX_REQUEST {
        return Err(invalid("the request is too long"));
    }
    let body = &data[end + 4..];
    Ok((body.len() >= length).then(|| Request {
        method: method.to_string(),
        path: path.to_string(),
        body: body[..length].to_vec(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_whole_request() {
        let full = b"POST /ac HTTP/1.1\r\nhost: x\r\nContent-length: 3\r\n\r\na=b";
        for n in 0..full.len() {
            assert!(parse_request(&full[..n]).unwrap().is_none());
        }
        let r = parse_request(full).unwrap().unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str(), r.body.as_slice()), ("POST", "/ac", &b"a=b"[..]));
        assert!(parse_request(b"POST / HTTP/1.0\r\nContent-Length: 99999999\r\n\r\n").is_err());
    }
}
