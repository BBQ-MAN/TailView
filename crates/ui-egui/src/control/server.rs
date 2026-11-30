//! 제어 채널 서버: 127.0.0.1 임시 포트, 실행마다 무작위 256비트 토큰(파일 0600), 연결 1개.
//! 프로토콜 판단은 `protocol`이 하고 여기서는 소켓·스레드·파일만 다룬다.

use super::png::encode_png;
use super::protocol::{
    Line, MAX_LINE, Request, base64_encode, check_auth, error_line, ok_line, parse_request,
    read_line_limited,
};
use super::{Call, Reply};
use serde_json::json;
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// 앱을 깨우는 콜백(요청이 들어오면 부른다).
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// `accept` 오류 뒤 잠깐 쉬는 시간.
const ACCEPT_ERROR_PAUSE: Duration = Duration::from_millis(50);

/// 인증 줄의 최대 길이(`auth ` + 64자 토큰보다 넉넉히).
const MAX_AUTH_LINE: usize = 256;

/// 서버 설정(시험에서 시간을 줄인다).
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// 토큰 파일을 둘 폴더.
    pub token_dir: PathBuf,
    /// 인증 단계 전체의 마감(1바이트씩 천천히 보내 슬롯을 잡는 연결을 끊는다).
    pub auth_timeout: Duration,
    /// 인증 뒤 아무 입력이 없을 수 있는 시간.
    pub idle_timeout: Duration,
    /// 앱의 답을 기다리는 시간.
    pub reply_timeout: Duration,
    /// 스크린샷 PNG 한 장의 최대 바이트(넘으면 `screenshot_failed`).
    pub max_png_bytes: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            token_dir: std::env::temp_dir(),
            auth_timeout: Duration::from_secs(5),
            idle_timeout: Duration::from_secs(30),
            reply_timeout: Duration::from_secs(20),
            max_png_bytes: 32 * 1024 * 1024,
        }
    }
}

/// 실행 중인 제어 채널. 버리면 닫고 토큰 파일을 지운다.
pub struct Server {
    pub port: u16,
    pub token_path: PathBuf,
    /// 앱이 처리할 요청.
    pub calls: Receiver<Call>,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_bytes<const N: usize>() -> io::Result<[u8; N]> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(buf)
}

/// 새 파일(이미 있으면 실패)에 토큰을 쓴다. 유닉스는 소유자만 읽기·쓰기(0600).
/// Windows는 사용자 전용 임시 폴더의 기본 권한에 맡긴다.
fn write_token_file(dir: &Path, token: &str) -> io::Result<PathBuf> {
    for _ in 0..8 {
        let name = format!(
            "tailview-control-{}-{}.token",
            std::process::id(),
            hex(&random_bytes::<6>()?)
        );
        let path = dir.join(name);
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        match opts.open(&path) {
            Ok(mut f) => return finish_token_file(&mut f, &path, token),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("token file name collision"))
}

/// 토큰을 쓴다. 쓰기가 실패하면 반쯤 쓴 파일을 지운다(다른 프로세스가 빈 토큰을 읽지 않게).
fn finish_token_file(f: &mut impl Write, path: &Path, token: &str) -> io::Result<PathBuf> {
    if let Err(e) = f.write_all(token.as_bytes()) {
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(path.to_path_buf())
}

/// 임시 포트로 열고 토큰 파일을 만든다.
pub fn start(cfg: ServerConfig, wake: Wake) -> io::Result<Server> {
    let token = hex(&random_bytes::<32>()?);
    let token_path = write_token_file(&cfg.token_dir, &token)?;
    let bound = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|l| Ok((l.local_addr()?, l)));
    let (addr, listener) = match bound {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&token_path);
            return Err(e);
        }
    };
    let (tx, calls) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let accept_stop = Arc::clone(&stop);
    let spawned = std::thread::Builder::new()
        .name("tailview-control".into())
        .spawn(move || accept_loop(&listener, &accept_stop, &token, &tx, &wake, &cfg));
    if let Err(e) = spawned {
        let _ = std::fs::remove_file(&token_path);
        return Err(e);
    }
    Ok(Server {
        port: addr.port(),
        token_path,
        calls,
        addr,
        stop,
    })
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // accept에서 깨운다(연결이 곧 끊기므로 무해).
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(200));
        let _ = std::fs::remove_file(&self.token_path);
    }
}

fn accept_loop(
    listener: &TcpListener,
    stop: &Arc<AtomicBool>,
    token: &str,
    tx: &Sender<Call>,
    wake: &Wake,
    cfg: &ServerConfig,
) {
    let active = Arc::new(AtomicBool::new(false));
    for conn in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = conn else {
            // 열린 파일 수 초과 같은 오류가 계속되면 바쁜 루프가 된다.
            std::thread::sleep(ACCEPT_ERROR_PAUSE);
            continue;
        };
        // 연결은 한 번에 하나: 이미 있으면 새 연결은 바로 닫는다.
        if active.swap(true, Ordering::SeqCst) {
            continue;
        }
        let (token, tx, wake, cfg) = (token.to_owned(), tx.clone(), Arc::clone(wake), cfg.clone());
        let flag = Arc::clone(&active);
        let spawned = std::thread::Builder::new()
            .name("tailview-control-conn".into())
            .spawn(move || {
                serve(&stream, &token, &tx, &wake, &cfg);
                flag.store(false, Ordering::SeqCst);
            });
        if spawned.is_err() {
            active.store(false, Ordering::SeqCst);
        }
    }
}

fn send_line(mut stream: &TcpStream, line: &str) -> io::Result<()> {
    stream.write_all(line.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()
}

/// 읽을 때마다 소켓 읽기 시한을 남은 시간으로 다시 정한다: 한 번 읽기 시한(`per_read`)과 총 마감(`deadline`) 중
/// 짧은 쪽. 마감이 지났으면 읽지 않고 시간 초과.
struct TimedRead {
    stream: TcpStream,
    per_read: Duration,
    deadline: Option<Instant>,
}

impl Read for TimedRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let wait = match self.deadline {
            Some(d) => {
                let left = d.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                left.min(self.per_read)
            }
            None => self.per_read,
        };
        self.stream.set_read_timeout(Some(wait))?;
        self.stream.read(buf)
    }
}

/// 한 연결을 끝까지 처리한다. 반환하면(= 스트림이 버려지면) 연결이 닫힌다.
fn serve(stream: &TcpStream, token: &str, tx: &Sender<Call>, wake: &Wake, cfg: &ServerConfig) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_nodelay(true);
    let Ok(read_half) = stream.try_clone() else {
        return;
    };
    // 인증 단계는 총 마감(`auth_timeout`) 안에 끝나야 한다. 인증 뒤에는 읽기마다 유휴 시한.
    let timed = TimedRead {
        stream: read_half,
        per_read: cfg.auth_timeout,
        deadline: Some(Instant::now() + cfg.auth_timeout),
    };
    let mut reader = BufReader::with_capacity(8 * 1024, timed);

    match read_line_limited(&mut reader, MAX_AUTH_LINE) {
        Ok(Line::Data(l)) if check_auth(&l, token) => {}
        _ => return, // 인증 실패는 답 없이 끊는다.
    }
    reader.get_mut().deadline = None;
    reader.get_mut().per_read = cfg.idle_timeout;
    if send_line(stream, &ok_line(json!({}))).is_err() {
        return;
    }
    loop {
        let line = match read_line_limited(&mut reader, MAX_LINE) {
            Ok(Line::Data(l)) => l,
            _ => return, // 너무 긴 줄·닫힘·유휴 시간 초과·읽기 오류
        };
        let reply = match parse_request(&line) {
            Ok(request) => answer(tx, wake, cfg, request),
            Err(e) if e.is_fatal() => return,
            Err(e) => error_line(e.code()),
        };
        if send_line(stream, &reply).is_err() {
            return;
        }
    }
}

/// 요청을 앱에 넘기고 답을 한 줄 JSON으로 만든다.
fn answer(tx: &Sender<Call>, wake: &Wake, cfg: &ServerConfig, request: Request) -> String {
    let (reply_tx, reply_rx) = mpsc::channel();
    if tx
        .send(Call {
            request,
            reply: reply_tx,
        })
        .is_err()
    {
        return error_line("app_closed");
    }
    wake();
    match reply_rx.recv_timeout(cfg.reply_timeout) {
        Ok(Reply::Done) => ok_line(json!({})),
        Ok(Reply::State(state)) => ok_line(json!({ "state": state })),
        Ok(Reply::Rejected(why)) => error_line(why),
        Ok(Reply::Shot(shot)) => match encode_png(&shot) {
            Ok(png) if png.len() <= cfg.max_png_bytes => ok_line(json!({
                "width": shot.width,
                "height": shot.height,
                "png_base64": base64_encode(&png),
            })),
            Ok(_) | Err(_) => error_line("screenshot_failed"),
        },
        Err(_) => error_line("timeout"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingWriter;
    impl Write for FailingWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("disk full"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_failed_token_write_removes_the_half_written_file() {
        let path = std::env::temp_dir().join(format!("tailview-token-fail-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        let err = finish_token_file(&mut FailingWriter, &path, "secret").unwrap_err();
        assert_eq!(err.to_string(), "disk full");
        assert!(!path.exists(), "토큰 파일이 남았다");
        // 성공하면 파일을 그대로 둔다.
        std::fs::write(&path, b"").unwrap();
        let mut sink = Vec::new();
        assert_eq!(finish_token_file(&mut sink, &path, "secret").unwrap(), path);
        assert_eq!(sink, b"secret");
        assert!(path.exists());
        let _ = std::fs::remove_file(&path);
    }
}
