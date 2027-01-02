//! Drawing tools run in a child process with a memory and time limit.
//!
//! The PDF reader has no limit on how far a stream inflates or how often a
//! form draws other forms. A small hostile or broken PDF could otherwise
//! abort the whole MCP server (out of memory, which no panic guard catches)
//! or block it for good (ARCH-027, ARCH-028). So each drawing call runs in
//! a fresh copy of the same executable, started with
//! [`WORKER_ENV`] set to the library folder: it caps its own heap with
//! [`CappedAlloc`], answers one call on stdout and exits. The server kills
//! it after [`timeout`] and reports a plain error; the session goes on.
//!
//! A worker never outlives its use, also when the server is terminated and
//! can stop nothing any more: the server holds the worker's stdin open for as
//! long as it waits, and the worker exits when that pipe closes, which the
//! system does when the server's process ends, however it ends; and it exits
//! by itself [`GRACE`] after the time limit ([`guard_life`]).
//!
//! The tools that only calculate a stored design (`calc`, `calc_breakdown`,
//! `line_details`, `get_project`) and the export list that reads it
//! (`export_list`; HUNTC-001) run the same way, with [`CALC_TIMEOUT`]: the
//! count limits of `check_limits` and the work bound of
//! `tectora_core::work` keep a design to seconds, and the worker is the
//! deadline for whatever still takes too long (ARCH-002).

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tectora_core::store::Store;

use crate::server::{Server, ToolResult};

/// Set (to the library folder) in the environment of a drawing worker.
pub const WORKER_ENV: &str = "TECTORA_DRAWING_WORKER";
/// The client name, passed on so the worker's live status names it.
const CLIENT_ENV: &str = "TECTORA_DRAWING_CLIENT";
/// Overrides the time limit, seconds (tests).
const TIMEOUT_ENV: &str = "TECTORA_DRAWING_TIMEOUT_S";
/// Overrides the memory limit, MiB (tests).
const MEMORY_ENV: &str = "TECTORA_DRAWING_MEMORY_MB";
/// Overrides the time limit of a calculation, seconds (tests).
const CALC_TIMEOUT_ENV: &str = "TECTORA_CALC_TIMEOUT_S";
/// Set by a server that holds the worker's stdin open while it waits. A
/// server still running from before an update closes it at once, and its
/// workers must not take that for its end.
const HELD_ENV: &str = "TECTORA_WORKER_STDIN_HELD";
/// Wall-clock time a calculation over MCP may take.
const CALC_TIMEOUT: Duration = Duration::from_secs(60);

/// Heap a drawing call may use. A dense A0 plot with a 4096 px render
/// needs a few hundred MB.
const MEMORY_LIMIT: usize = 1536 * 1024 * 1024;
/// Wall-clock time a drawing call may take.
const TIMEOUT: Duration = Duration::from_secs(90);
/// How long after the limit a worker ends by itself: a server that is there
/// has stopped it by then and told the client why.
const GRACE: Duration = Duration::from_secs(5);
/// The exit code of a worker that ended itself at its deadline: a server that
/// was asleep by then tells the time limit, not a failure.
pub(crate) const DEADLINE_EXIT: i32 = 75;

/// The tools that calculate a whole stored design and change nothing in
/// it: they run in a worker with [`CALC_TIMEOUT`] and within the work bound
/// of `tectora_core::work`.
pub fn calculates(name: &str) -> bool {
    matches!(
        name,
        "calc" | "calc_breakdown" | "line_details" | "get_project" | "export_list"
    )
}

/// The calculating tools refused as a whole when the job is over the work
/// bound. `get_project` bounds only its figures and still returns the walls
/// of a job too complex to calculate, so it can be repaired (ARCH-103).
/// `export_list` bounds its calculation and its writing each, as the app's
/// export does (`INP-004`).
pub fn bounds_whole_call(name: &str) -> bool {
    calculates(name) && !matches!(name, "get_project" | "export_list")
}

/// The tools that open a PDF (`list_drawings` only lists file names).
pub fn opens_pdf(name: &str) -> bool {
    matches!(
        name,
        "drawing_info"
            | "view_drawing"
            | "drawing_lines"
            | "measure_drawing"
            | "drawing_dimensions"
            | "trace_outline"
    )
}

static LIMIT: AtomicUsize = AtomicUsize::new(usize::MAX);
static USED: AtomicUsize = AtomicUsize::new(0);

/// The system allocator with an optional cap on the bytes in use. The cap is
/// off (`usize::MAX`) except in a drawing worker; an allocation over it
/// fails, and Rust then aborts the worker, not the server.
pub struct CappedAlloc;

fn reserve(size: usize) -> bool {
    let limit = LIMIT.load(Ordering::Relaxed);
    if limit == usize::MAX {
        USED.fetch_add(size, Ordering::Relaxed);
        return true;
    }
    let mut used = USED.load(Ordering::Relaxed);
    loop {
        let Some(next) = used.checked_add(size).filter(|n| *n <= limit) else {
            return false;
        };
        match USED.compare_exchange_weak(used, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(now) => used = now,
        }
    }
}

fn release(size: usize) {
    USED.fetch_sub(size, Ordering::Relaxed);
}

// SAFETY: every call is forwarded to `System` with the same layout and
// pointer; the counter only decides whether to forward an allocation.
unsafe impl GlobalAlloc for CappedAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !reserve(layout.size()) {
            return std::ptr::null_mut();
        }
        // SAFETY: same contract as the caller's.
        let p = unsafe { System.alloc(layout) };
        if p.is_null() {
            release(layout.size());
        }
        p
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !reserve(layout.size()) {
            return std::ptr::null_mut();
        }
        // SAFETY: same contract as the caller's.
        let p = unsafe { System.alloc_zeroed(layout) };
        if p.is_null() {
            release(layout.size());
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` was allocated by `System` with `layout`.
        unsafe { System.dealloc(ptr, layout) };
        release(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old = layout.size();
        if new_size > old && !reserve(new_size - old) {
            return std::ptr::null_mut();
        }
        // SAFETY: `ptr` was allocated by `System` with `layout`.
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if p.is_null() {
            if new_size > old {
                release(new_size - old);
            }
        } else if new_size < old {
            release(old - new_size);
        }
        p
    }
}

#[global_allocator]
static GLOBAL: CappedAlloc = CappedAlloc;

fn env_number(key: &str) -> Option<u64> {
    std::env::var(key).ok()?.trim().parse().ok()
}

fn timeout(name: &str) -> Duration {
    if calculates(name) {
        env_number(CALC_TIMEOUT_ENV).map_or(CALC_TIMEOUT, Duration::from_secs)
    } else {
        env_number(TIMEOUT_ENV).map_or(TIMEOUT, Duration::from_secs)
    }
}

/// Runs as a drawing worker when [`WORKER_ENV`] is set: answers the one call
/// on stdin and returns true. False: not a worker, serve MCP as usual.
pub fn run_if_worker() -> bool {
    let Some(dir) = std::env::var_os(WORKER_ENV) else {
        return false;
    };
    let limit = env_number(MEMORY_ENV).map_or(MEMORY_LIMIT, |mb| (mb as usize) << 20);
    LIMIT.store(limit, Ordering::Relaxed);
    let answer = match worker_call(PathBuf::from(dir)) {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "err": e }),
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{answer}");
    let _ = out.flush();
    true
}

/// Ends this worker at `limit` and, when the server holds its stdin, once
/// that pipe closes. Threads of their own, because the call itself may never
/// come back to look.
fn guard_life(limit: Duration) -> std::io::Result<()> {
    let guard = |name: &str, code: i32, f: fn(Duration)| {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                f(limit);
                std::process::exit(code);
            })
            .map(|_| ())
    };
    guard("worker deadline", DEADLINE_EXIT, std::thread::sleep)?;
    if std::env::var_os(HELD_ENV).is_some() {
        guard("worker parent", 1, |_| {
            // Nothing more is sent: this returns when the pipe closes.
            let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        })?;
    }
    Ok(())
}

/// What the client is told of a worker that took longer than `limit`.
fn out_of_time(calc: bool, limit: Duration) -> String {
    let s = limit.as_secs();
    if calc {
        format!(
            "calculating the design took longer than {s} s and was stopped; it is too large or too complex. Ask the user to check or split it in the app"
        )
    } else {
        format!(
            "reading the drawing took longer than {s} s and was stopped; the PDF is too complex or damaged. Try another export of the drawing (for example a PDF printed from the CAD program, or an image)"
        )
    }
}

/// What the client is told of a worker that ended by itself without an answer,
/// with the exit `code` of its `status`.
pub(crate) fn no_answer(
    code: Option<i32>,
    status: &dyn std::fmt::Display,
    calc: bool,
    limit: Duration,
) -> String {
    if code == Some(DEADLINE_EXIT) {
        out_of_time(calc, limit)
    } else if calc {
        format!(
            "calculating the design needed more memory than allowed or failed ({status}) and was stopped; ask the user to check it in the app"
        )
    } else {
        format!(
            "reading the drawing needed more memory than allowed or failed ({status}) and was stopped; the PDF is too complex or damaged. Try another export of the drawing"
        )
    }
}

fn worker_call(dir: PathBuf) -> ToolResult {
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let call: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
    let name = call.get("name").and_then(Value::as_str).unwrap_or("");
    let sheet_shares = name == crate::tools::check::SHEET_SHARES;
    if !opens_pdf(name) && !calculates(name) && !sheet_shares {
        return Err(format!("not a worker tool: `{name}`"));
    }
    guard_life(timeout(name).saturating_add(GRACE))
        .map_err(|e| format!("cannot start the worker: {e}"))?;
    // The server opened the folder; one that is gone since is not made again.
    let mut server = Server::new(Store::at(dir));
    if let Ok(client) = std::env::var(CLIENT_ENV) {
        server.client = client;
    }
    let args = call.get("args").cloned().unwrap_or(json!({}));
    if sheet_shares {
        return tectora_core::model::guarded(|| server.sheet_shares_here(&args))?;
    }
    if bounds_whole_call(name) {
        return tectora_core::work::calculate(|| server.call_tool_unguarded(name, &args))?;
    }
    if calculates(name) {
        return tectora_core::model::guarded(|| server.call_tool_unguarded(name, &args))?;
    }
    tectora_core::model::guarded(|| server.call_drawing(name, &args).unwrap_or(Ok(Value::Null)))?
}

impl Server {
    /// A drawing tool in a worker process (see the module docs).
    pub(crate) fn call_drawing_isolated(&self, name: &str, args: &Value) -> Option<ToolResult> {
        if !opens_pdf(name) || cfg!(test) || std::env::var_os(WORKER_ENV).is_some() {
            return self.call_drawing(name, args);
        }
        Some(self.run_worker(name, args))
    }

    /// A calculating tool in a worker process (see the module docs); `None`
    /// for the other tools, which run here.
    pub(crate) fn call_calc_isolated(&self, name: &str, args: &Value) -> Option<ToolResult> {
        if !calculates(name) || cfg!(test) || std::env::var_os(WORKER_ENV).is_some() {
            return None;
        }
        Some(self.run_worker(name, args))
    }

    /// The drawn-line shares `check_roof` asks of its sheets
    /// (`tools::check::SHEET_SHARES`), all read in one drawing worker with
    /// one time budget: a PDF that fails or runs out of time or memory ends
    /// only that worker.
    pub(crate) fn run_sheet_worker(&self, args: &Value) -> ToolResult {
        if cfg!(test) || std::env::var_os(WORKER_ENV).is_some() {
            return tectora_core::model::guarded(|| self.sheet_shares_here(args))?;
        }
        self.run_worker(crate::tools::check::SHEET_SHARES, args)
    }

    fn run_worker(&self, name: &str, args: &Value) -> ToolResult {
        let exe = std::env::current_exe().map_err(|e| format!("cannot start the worker: {e}"))?;
        let mut child = Command::new(exe)
            .arg("mcp")
            .env(WORKER_ENV, &self.store.dir)
            .env(CLIENT_ENV, &self.client)
            .env(HELD_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot start the worker: {e}"))?;
        let request = json!({ "name": name, "args": args }).to_string();
        // Held until the worker has ended: its closing tells the worker that
        // this server is gone.
        let mut stdin = child.stdin.take();
        if let Some(stdin) = &mut stdin {
            let _ = writeln!(stdin, "{request}");
        }
        let mut stdout = child
            .stdout
            .take()
            .ok_or("cannot read the drawing reader")?;
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stdout.read_to_string(&mut text);
            text
        });
        let limit = timeout(name);
        let calc = calculates(name);
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < limit => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                Ok(None) | Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(out_of_time(calc, limit));
                }
            }
        };
        drop(stdin);
        let text = reader.join().unwrap_or_default();
        let answer: Option<Value> = text
            .lines()
            .last()
            .and_then(|l| serde_json::from_str(l).ok());
        match answer {
            Some(mut a) if a.get("ok").is_some() => Ok(a["ok"].take()),
            Some(a) if a.get("err").is_some() => Err(a["err"]
                .as_str()
                .unwrap_or("the drawing could not be read")
                .to_string()),
            _ => Err(no_answer(status.code(), &status, calc, limit)),
        }
    }
}
