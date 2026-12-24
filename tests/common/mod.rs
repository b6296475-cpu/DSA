// Modul bersama uji integrasi: klien HTTP mentah (std, tanpa dependensi
// baru) + spawner server uji Bli (binari target/debug/Bli mode Linux).
// Pengganti curl/jq/rg dari skrip shell lama (test-api.sh / test-update.sh).

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Resp {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Resp {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or(serde_json::Value::Null)
    }
    pub fn header(&self, nama: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(nama))
            .map(|(_, v)| v.as_str())
    }
    pub fn ada(&self, jarum: &str) -> bool {
        self.text().contains(jarum)
    }
}

/// Satu permintaan HTTP/1.1 ke 127.0.0.1:port (Connection: close).
pub fn http(port: u16, method: &str, url: &str, headers: &[(&str, &str)], body: &[u8]) -> Resp {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("gagal sambung ke server uji");
    stream.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    let mut req = format!("{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n", method, url, port);
    let body_len = if method == "POST" || method == "PUT" { Some(body.len()) } else { None };
    for (k, v) in headers {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    if let Some(n) = body_len {
        req.push_str(&format!("Content-Length: {}\r\n", n));
    }
    req.push_str("Connection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    if body_len.is_some() && !body.is_empty() {
        stream.write_all(body).unwrap();
    }
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();

    // pisahkan kepala dan isi
    let pos = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("respon tanpa pemisah kepala");
    let kepala = String::from_utf8_lossy(&buf[..pos]).to_string();
    let body = buf[pos + 4..].to_vec();
    let mut baris = kepala.lines();
    let status: u16 = baris
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let headers = baris
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    Resp { status, headers, body }
}

/// Pencatat jumlah laporan PASS/FAIL ala skrip shell lama.
pub struct PassFail {
    pub pass: usize,
    pub fail: usize,
}

impl PassFail {
    pub fn new() -> Self {
        PassFail { pass: 0, fail: 0 }
    }
    pub fn ok(&mut self, msg: &str) {
        self.pass += 1;
        println!("  ok   - {}", msg);
    }
    pub fn bad(&mut self, msg: &str) {
        self.fail += 1;
        println!("  GAGAL- {}", msg);
    }
    pub fn cek(&mut self, kondisi: bool, msg_ok: &str, msg_bad: &str) {
        if kondisi {
            self.ok(msg_ok);
        } else {
            self.bad(msg_bad);
        }
    }
    pub fn ringkas(&self) -> bool {
        println!("\nHASIL: {} lulus, {} gagal", self.pass, self.fail);
        self.fail == 0
    }
}

/// Server uji Bli: binari target/debug/Bli dijalankan pada port bebas
/// dengan folder aplikasi BLI_APP_DIR + BLI_CONFIG (dan env tambahan),
/// token dibaca dari keluaran standar.
pub struct Server {
    pub port: u16,
    pub token: String,
    child: std::process::Child,
    pub app_dir: PathBuf,
    pub test_dir: PathBuf,
    pub log_path: PathBuf,
}

impl Server {
    pub fn spawn(tag: &str, env_tambahan: &[(&str, &str)]) -> Server {
        let test_dir = std::env::temp_dir().join(format!(
            "bli-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let app_dir = test_dir.join("app");
        std::fs::create_dir_all(&app_dir).expect("gagal membuat folder uji");
        Server::spawn_di(tag, &test_dir, &app_dir, env_tambahan)
    }

    pub fn spawn_di(
        _tag: &str,
        test_dir: &Path,
        app_dir: &Path,
        env_tambahan: &[(&str, &str)],
    ) -> Server {
        // pilih port bebas: ikat lalu lepas (race kecil, diterima — sama
        // seperti pola skrip lama yang memakai port tetap).
        let port = {
            let l = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("gagal memilih port");
            l.local_addr().unwrap().port()
        };
        let log_path = test_dir.join("server.log");
        let log_file = std::fs::File::create(&log_path).expect("gagal membuat log server");
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_Bli"));
        cmd.arg(port.to_string())
            .env("BLI_APP_DIR", app_dir)
            .env("BLI_CONFIG", test_dir.join("config.json"))
            .stdout(std::process::Stdio::from(log_file))
            .stderr(std::process::Stdio::null());
        for (k, v) in env_tambahan {
            cmd.env(k, v);
        }
        let child = cmd.spawn().expect("gagal menjalankan binari uji Bli");

        // tunggu token muncul di log (maks 10 detik)
        let mulai = Instant::now();
        let mut token = String::new();
        while mulai.elapsed() < Duration::from_secs(10) {
            if let Ok(s) = std::fs::read_to_string(&log_path) {
                for l in s.lines() {
                    if let Some(i) = l.find("token : ") {
                        token = l[i + 8..].trim().to_string();
                    }
                }
                if !token.is_empty() {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if token.is_empty() {
            panic!(
                "server uji tidak jalan / token tidak ketemu (log: {})",
                log_path.display()
            );
        }
        Server {
            port,
            token,
            child,
            app_dir: app_dir.to_path_buf(),
            test_dir: test_dir.to_path_buf(),
            log_path,
        }
    }

    pub fn auth(&self) -> Vec<(&'static str, String)> {
        vec![("X-NPB-Token", self.token.clone())]
    }

    /// POST JSON ke /api/<endpoint> dengan token.
    pub fn jpost(&self, endpoint: &str, body: &str) -> Resp {
        let mut h = self.auth();
        h.push(("Content-Type", "application/json".to_string()));
        http(
            self.port,
            "POST",
            &format!("/api/{}", endpoint),
            &h.iter().map(|(a, b)| (*a, b.as_str())).collect::<Vec<_>>(),
            body.as_bytes(),
        )
    }

    /// POST JSON ke /api/<endpoint> — hanya status.
    pub fn jcode(&self, endpoint: &str, body: &str) -> u16 {
        self.jpost(endpoint, body).status
    }

    /// GET path bebas tanpa token.
    pub fn get(&self, path: &str) -> Resp {
        http(self.port, "GET", path, &[], &[])
    }

    pub fn henti(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.henti();
    }
}

/// Persentase-encode sisi kueri PUT fs/write (meniru encodeURIComponent
/// untuk karakter path umum: spasi, /, unicode).
pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
