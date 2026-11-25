//! 제어 채널 통합 시험(로컬 루프백 소켓). 완료 조건 8: 토큰 없는 연결 거부, HTTP 줄 거부,
//! 한 줄 64 KiB 초과 거부, 허용 목록 밖 명령 거부. `control` 기능 빌드에서만 돈다.
#![cfg(feature = "control")]

// clippy의 "시험 코드" 예외는 `cfg(test)` 모듈 안에서만 적용된다.
#[cfg(test)]
mod channel {
    use serde_json::Value;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{Ipv4Addr, TcpStream};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;
    use tailview_core::Command;
    use tailview_ui::control::protocol::{MAX_LINE, Request};
    use tailview_ui::control::server::{self, Server, ServerConfig};
    use tailview_ui::control::{Reply, Shot};

    struct Fixture {
        server: Server,
        token: String,
        wakes: Arc<AtomicUsize>,
        dir: std::path::PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture_with(tag: &str, tweak: impl FnOnce(&mut ServerConfig)) -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "tailview-control-test-{}-{tag}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = ServerConfig {
            token_dir: dir.clone(),
            ..ServerConfig::default()
        };
        tweak(&mut cfg);
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&wakes);
        let server = server::start(
            cfg,
            Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .unwrap();
        let token = std::fs::read_to_string(&server.token_path).unwrap();
        Fixture {
            server,
            token,
            wakes,
            dir,
        }
    }

    fn fixture(tag: &str) -> Fixture {
        fixture_with(tag, |_| {})
    }

    fn connect(f: &Fixture) -> TcpStream {
        let s = TcpStream::connect((Ipv4Addr::LOCALHOST, f.server.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s
    }

    fn authed(f: &Fixture) -> (TcpStream, BufReader<TcpStream>) {
        let mut s = connect(f);
        writeln!(s, "auth {}", f.token).unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        assert_eq!(read_json(&mut r)["ok"], Value::Bool(true));
        (s, r)
    }

    fn read_json(r: &mut BufReader<TcpStream>) -> Value {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("JSON 아님 {line:?}: {e}"))
    }

    /// 서버가 연결을 닫았는가(데이터 없이 EOF 또는 reset).
    fn is_closed(s: &mut TcpStream) -> bool {
        let mut buf = [0u8; 64];
        match s.read(&mut buf) {
            Ok(0) => true,
            Ok(_) => false,
            Err(e) => matches!(
                e.kind(),
                std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::ConnectionAborted
            ),
        }
    }

    fn no_call_arrives(f: &Fixture) {
        assert!(matches!(
            f.server.calls.recv_timeout(Duration::from_millis(150)),
            Err(RecvTimeoutError::Timeout)
        ));
    }

    #[test]
    fn binds_loopback_ephemeral_port() {
        let f = fixture("bind");
        assert_ne!(f.server.port, 0);
        let a = fixture("bind2");
        assert_ne!(f.server.port, a.server.port, "임시 포트는 실행마다 다르다");
    }

    #[test]
    fn token_is_256_bits_random_per_run_in_0600_file() {
        let a = fixture("tok-a");
        let b = fixture("tok-b");
        assert_eq!(a.token.len(), 64);
        assert!(a.token.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a.token, b.token);
        assert_ne!(a.server.token_path, b.server.token_path);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&a.server.token_path)
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn token_file_is_removed_when_server_stops() {
        let dir =
            std::env::temp_dir().join(format!("tailview-control-test-{}-rm", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = ServerConfig {
            token_dir: dir.clone(),
            ..ServerConfig::default()
        };
        let s = server::start(cfg, Arc::new(|| {})).unwrap();
        let path = s.token_path.clone();
        assert!(path.exists());
        drop(s);
        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn connection_without_token_is_closed_and_nothing_reaches_the_app() {
        let f = fixture("notoken");
        let mut s = connect(&f);
        writeln!(s, r#"{{"cmd":"state"}}"#).unwrap();
        assert!(is_closed(&mut s));
        no_call_arrives(&f);
    }

    #[test]
    fn wrong_or_malformed_token_is_closed_without_a_reply() {
        let f = fixture("badtoken");
        let wrong = "0".repeat(64);
        for line in [
            format!("auth {wrong}"),
            format!("auth {}x", f.token),
            format!("auth {}", &f.token[..63]),
            "auth".to_owned(),
            "auth ".to_owned(),
            f.token.clone(),
            String::new(),
        ] {
            let mut s = connect(&f);
            writeln!(s, "{line}").unwrap();
            assert!(is_closed(&mut s), "{line:?}");
        }
        no_call_arrives(&f);
    }

    #[test]
    fn http_request_line_is_closed_before_and_after_auth() {
        let f = fixture("http");
        for first in [
            "GET / HTTP/1.1\r\n",
            "POST /x HTTP/1.1\r\n",
            "PUT / HTTP/1.1\r\n",
            "OPTIONS * HTTP/1.1\r\n",
        ] {
            let mut s = connect(&f);
            s.write_all(first.as_bytes()).unwrap();
            assert!(is_closed(&mut s), "{first:?}");
        }
        let (mut s, _r) = authed(&f);
        s.write_all(b"GET / HTTP/1.1\r\n").unwrap();
        assert!(is_closed(&mut s));
        no_call_arrives(&f);
    }

    #[test]
    fn line_over_64_kib_is_closed_before_and_after_auth() {
        let f = fixture("long");
        assert_eq!(MAX_LINE, 64 * 1024);
        let mut s = connect(&f);
        let _ = s.write_all(&vec![b'a'; MAX_LINE + 10]);
        assert!(is_closed(&mut s));

        let (mut s, _r) = authed(&f);
        let mut line = br#"{"cmd":"state","x":""#.to_vec();
        line.extend(std::iter::repeat_n(b'a', MAX_LINE));
        line.extend_from_slice(b"\"}\n");
        let _ = s.write_all(&line);
        assert!(is_closed(&mut s));
        no_call_arrives(&f);
    }

    #[test]
    fn line_without_newline_cannot_exhaust_memory() {
        let f = fixture("nonl");
        let (mut s, _r) = authed(&f);
        // 줄바꿈 없이 상한을 넘기면 서버가 끊는다(끊긴 뒤 쓰기는 실패할 수 있다).
        let chunk = vec![b'{'; 8192];
        for _ in 0..20 {
            if s.write_all(&chunk).is_err() {
                break;
            }
        }
        assert!(is_closed(&mut s));
    }

    #[test]
    fn commands_outside_the_allow_list_are_rejected_and_never_reach_the_app() {
        let f = fixture("deny");
        let (mut s, mut r) = authed(&f);
        for cmd in [
            "app.quit",
            "file.open_dialog",
            "file.close",
            "view.pan",
            "view.zoom_at",
            "no.such",
        ] {
            writeln!(s, r#"{{"cmd":"{cmd}"}}"#).unwrap();
            let v = read_json(&mut r);
            assert_eq!(v["ok"], Value::Bool(false), "{cmd}");
            let want = if cmd == "no.such" {
                "unknown_command"
            } else {
                "not_allowed"
            };
            assert_eq!(v["error"], Value::String(want.into()), "{cmd}");
        }
        // 연결은 계속 쓸 수 있다.
        writeln!(s, "{{\"cmd\":\"screenshot\",\"path\":\"/tmp/x.png\"}}").unwrap();
        assert_eq!(read_json(&mut r)["error"], "bad_request");
        writeln!(s, "not json at all").unwrap();
        assert!(is_closed(&mut s));
        no_call_arrives(&f);
    }

    #[test]
    fn allowed_command_is_forwarded_to_the_app_and_wakes_it() {
        let f = fixture("exec");
        let (mut s, mut r) = authed(&f);
        writeln!(s, r#"{{"cmd":"view.zoom_in"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(call.request, Request::Execute(Command::ZoomIn));
        call.reply.send(Reply::Done).unwrap();
        assert_eq!(read_json(&mut r)["ok"], Value::Bool(true));
        assert!(f.wakes.load(Ordering::SeqCst) >= 1);

        writeln!(s, r#"{{"cmd":"file.open","arg":"/tmp/a.png"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            call.request,
            Request::Execute(Command::Open("/tmp/a.png".into()))
        );
        call.reply.send(Reply::Done).unwrap();
        assert_eq!(read_json(&mut r)["ok"], Value::Bool(true));
    }

    #[test]
    fn state_reply_is_returned_as_json() {
        let f = fixture("state");
        let (mut s, mut r) = authed(&f);
        writeln!(s, r#"{{"cmd":"state"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(call.request, Request::State);
        call.reply
            .send(Reply::State(serde_json::json!({"loading": false})))
            .unwrap();
        let v = read_json(&mut r);
        assert_eq!(v["state"]["loading"], Value::Bool(false));
    }

    #[test]
    fn screenshot_comes_back_over_the_socket_as_base64_png_without_a_path() {
        let f = fixture("shot");
        let (mut s, mut r) = authed(&f);
        writeln!(s, r#"{{"cmd":"screenshot"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(call.request, Request::Screenshot);
        call.reply
            .send(Reply::Shot(Shot {
                width: 2,
                height: 1,
                rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
            }))
            .unwrap();
        let v = read_json(&mut r);
        assert_eq!(v["ok"], Value::Bool(true));
        assert_eq!(
            (v["width"].as_u64(), v["height"].as_u64()),
            (Some(2), Some(1))
        );
        // PNG 매직 8바이트의 base64.
        assert!(v["png_base64"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    }

    #[test]
    fn only_one_connection_at_a_time() {
        let f = fixture("one");
        let (_s1, mut r1) = authed(&f);
        let mut second = connect(&f);
        let _ = writeln!(second, "auth {}", f.token);
        assert!(is_closed(&mut second), "두 번째 연결은 거부");
        // 첫 연결은 영향 없음.
        let (mut s1, _) = (r1.get_ref().try_clone().unwrap(), ());
        writeln!(s1, r#"{{"cmd":"view.fit","x":1}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        call.reply.send(Reply::Done).unwrap();
        assert_eq!(read_json(&mut r1)["ok"], Value::Bool(true));
    }

    #[test]
    fn slot_is_freed_after_the_first_connection_closes() {
        let f = fixture("free");
        let (s1, r1) = authed(&f);
        drop((s1, r1));
        // 서버가 닫힘을 알아채고 자리를 비울 때까지 잠깐 기다리며 다시 시도한다.
        let mut ok = false;
        for _ in 0..50 {
            let mut s = connect(&f);
            writeln!(s, "auth {}", f.token).unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut line = String::new();
            if r.read_line(&mut line).is_ok() && line.contains("\"ok\":true") {
                ok = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(ok);
    }

    #[test]
    fn idle_connection_is_closed_after_the_idle_timeout() {
        let f = fixture_with("idle", |c| c.idle_timeout = Duration::from_millis(300));
        let (mut s, _r) = authed(&f);
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert!(is_closed(&mut s));
    }

    #[test]
    fn silent_connection_is_closed_after_the_auth_timeout() {
        let f = fixture_with("authto", |c| c.auth_timeout = Duration::from_millis(300));
        let mut s = connect(&f);
        assert!(is_closed(&mut s));
    }

    #[test]
    fn default_timeouts_match_the_threat_model() {
        let c = ServerConfig::default();
        assert_eq!(c.idle_timeout, Duration::from_secs(30));
        assert_eq!(c.auth_timeout, Duration::from_secs(5), "인증 단계 총 마감");
        assert_eq!(c.max_png_bytes, 32 * 1024 * 1024);
    }

    #[test]
    fn a_client_dripping_one_byte_at_a_time_is_cut_off_at_the_total_auth_deadline() {
        let f = fixture_with("drip", |c| c.auth_timeout = Duration::from_millis(600));
        let mut s = connect(&f);
        s.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        let start = std::time::Instant::now();
        let mut cut_off = None;
        // 100 ms마다 1바이트: 읽기 한 번의 시한(600 ms)은 한 번도 안 지나지만 총 마감은 지난다.
        while start.elapsed() < Duration::from_secs(4) {
            if s.write_all(b"a").is_err() {
                cut_off = Some(start.elapsed());
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            let mut b = [0u8; 8];
            match s.read(&mut b) {
                Ok(0) => {
                    cut_off = Some(start.elapsed());
                    break;
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => {
                    cut_off = Some(start.elapsed());
                    break;
                }
            }
        }
        let at = cut_off.expect("천천히 보내는 연결이 끊기지 않았다");
        assert!(at < Duration::from_millis(1500), "{at:?}");
        no_call_arrives(&f);
    }

    #[test]
    fn a_slow_but_in_time_auth_still_succeeds_and_the_idle_timeout_is_per_read() {
        let f = fixture_with("slowok", |c| c.auth_timeout = Duration::from_secs(2));
        let mut s = connect(&f);
        for chunk in format!("auth {}\n", f.token).as_bytes().chunks(16) {
            s.write_all(chunk).unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        let mut r = BufReader::new(s.try_clone().unwrap());
        assert_eq!(read_json(&mut r)["ok"], Value::Bool(true));
    }

    #[test]
    fn screenshot_over_the_size_cap_is_an_error_not_a_giant_reply() {
        let f = fixture_with("shotcap", |c| c.max_png_bytes = 40);
        let (mut s, mut r) = authed(&f);
        writeln!(s, r#"{{"cmd":"screenshot"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        call.reply
            .send(Reply::Shot(Shot {
                width: 2,
                height: 1,
                rgba: vec![255, 0, 0, 255, 0, 0, 255, 255],
            }))
            .unwrap();
        let v = read_json(&mut r);
        assert_eq!(v["ok"], Value::Bool(false));
        assert_eq!(v["error"], "screenshot_failed");
        assert!(v.get("png_base64").is_none());
        // 연결은 계속 쓸 수 있다.
        writeln!(s, r#"{{"cmd":"state"}}"#).unwrap();
        let call = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        call.reply.send(Reply::Done).unwrap();
        assert_eq!(read_json(&mut r)["ok"], Value::Bool(true));
    }

    #[test]
    fn unanswered_request_times_out_with_an_error_reply() {
        let f = fixture_with("noreply", |c| c.reply_timeout = Duration::from_millis(200));
        let (mut s, mut r) = authed(&f);
        writeln!(s, r#"{{"cmd":"state"}}"#).unwrap();
        let _held = f.server.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(read_json(&mut r)["error"], "timeout");
    }
}
