//! SES-01: no drawing worker outlives its server or its time limit, however
//! hostile the PDF it reads.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tectora-orphans-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    dir
}

/// A PDF whose forms each draw the next one twice, 40 deep: 2^40 lines.
fn endless_pdf() -> Vec<u8> {
    let stream = |dict: &str, data: &str| {
        format!(
            "<< {dict} /Length {} >>\nstream\n{data}\nendstream",
            data.len()
        )
    };
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /F 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        stream("", "/F Do /F Do"),
    ];
    let form = "/Type /XObject /Subtype /Form /BBox [0 0 200 200]";
    for next in 6..45 {
        let dict = format!("{form} /Resources << /XObject << /F {next} 0 R >> >>");
        objects.push(stream(&dict, "/F Do /F Do"));
    }
    objects.push(stream(form, "1 1 m 50 50 l S"));
    let mut p = "%PDF-1.4\n".to_string();
    let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (i, o) in objects.iter().enumerate() {
        xref += &format!("{:010} 00000 n \n", p.len());
        p += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let at = p.len();
    p += &format!(
        "{xref}trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n",
        objects.len() + 1
    );
    p.into_bytes()
}

fn command(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tectora"));
    c.arg("mcp")
        .env("TECTORA_CONFIG_DIR", dir.join("config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    c
}

/// A worker as the server starts it, reading the endless PDF with a time
/// limit of `limit` seconds.
fn worker(dir: &Path, limit: &str) -> Child {
    let path = dir.join("lib").join("endless.pdf");
    std::fs::write(&path, endless_pdf()).unwrap();
    let mut child = command(dir)
        .env("TECTORA_DRAWING_WORKER", dir.join("lib"))
        .env("TECTORA_WORKER_STDIN_HELD", "1")
        .env("TECTORA_DRAWING_TIMEOUT_S", limit)
        .spawn()
        .unwrap();
    let call = json!({ "name": "drawing_info", "args": { "path": path } });
    writeln!(child.stdin.as_mut().unwrap(), "{call}").unwrap();
    child
}

/// How the child ended, `None` when it still ran after `bound` (killed then).
fn ended(child: &mut Child, bound: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    while start.elapsed() < bound {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// The end of the server closes the pipe it holds: on every system the
/// worker sees that and ends, in the middle of the PDF.
#[test]
fn a_worker_ends_when_the_pipe_of_its_server_closes() {
    let dir = scratch("pipe");
    let mut child = worker(&dir, "600");
    std::thread::sleep(Duration::from_secs(1));
    assert!(
        child.try_wait().unwrap().is_none(),
        "the PDF is not endless"
    );
    drop(child.stdin.take());
    let end = ended(&mut child, Duration::from_secs(20));
    assert!(end.is_some_and(|s| !s.success()), "{end:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Without anyone to stop it the worker ends by itself after its limit.
#[test]
fn a_worker_ends_by_itself_after_its_time_limit() {
    let dir = scratch("limit");
    let mut child = worker(&dir, "1");
    let end = ended(&mut child, Duration::from_secs(40));
    assert!(end.is_some_and(|s| !s.success()), "{end:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every running process with its parent.
#[cfg(unix)]
fn processes() -> Vec<(u32, u32)> {
    let out = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,stat="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let ids = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
            // An ended process that no one has asked about yet is a zombie.
            (!w.next()?.starts_with('Z')).then_some(ids)
        })
        .collect()
}

/// The whole chain: the server is killed during a call and leaves no worker.
/// (Windows has no `ps`; the pipe test above covers the worker's part.)
#[cfg(unix)]
#[test]
fn a_killed_server_leaves_no_worker() {
    let dir = scratch("killed");
    let path = dir.join("lib").join("endless.pdf");
    std::fs::write(&path, endless_pdf()).unwrap();
    let mut server = command(&dir)
        .arg("--dir")
        .arg(dir.join("lib"))
        .env("TECTORA_DRAWING_TIMEOUT_S", "600")
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    let mut line = String::new();
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" })
    )
    .unwrap();
    out.read_line(&mut line).unwrap();
    let call = json!({ "name": "drawing_info", "arguments": { "path": path } });
    writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": call })
    )
    .unwrap();
    let start = Instant::now();
    let worker = loop {
        let mine = processes().into_iter().find(|(_, up)| *up == server.id());
        if let Some((pid, _)) = mine {
            break pid;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no worker");
        std::thread::sleep(Duration::from_millis(50));
    };
    // Into the PDF.
    std::thread::sleep(Duration::from_secs(1));
    server.kill().unwrap();
    server.wait().unwrap();
    let start = Instant::now();
    let left = loop {
        let left = processes().iter().any(|(pid, _)| *pid == worker);
        if !left || start.elapsed() > Duration::from_secs(20) {
            break left;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if left {
        let _ = Command::new("kill")
            .args(["-9", &worker.to_string()])
            .status();
    }
    assert!(!left, "worker {worker} outlived its server");
    let _ = std::fs::remove_dir_all(&dir);
}
