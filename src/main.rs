//! Standalone `balatro-coach-helper` CLI: watches `public_hand.json` and writes `policy_hint.json`.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, SystemTime};

use balatro_coach::advisor::advise;
use balatro_coach::hint::{format_advice, format_cash_out, format_unsupported, is_round_eval, write_hint_atomic};
use balatro_coach::onnx_policy::OnnxPolicy;
use balatro_coach_obs::json_input::build_from_public_json;
use serde_json::Value;

const WEIGHTS_NAME: &str = "balatro-coach-SP320M.onnx";
const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Cli {
    weights: Option<PathBuf>,
    dir: Option<PathBuf>,
    once: Option<PathBuf>,
    poll_ms: u64,
    top_k: usize,
    log_jsonl: Option<PathBuf>,
    show_help: bool,
    show_version: bool,
}

fn parse_args() -> Result<Cli, String> {
    let mut cli = Cli {
        weights: None, dir: None, once: None, poll_ms: 150, top_k: 3,
        log_jsonl: None, show_help: false, show_version: false,
    };
    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => cli.show_help = true,
            "-V" | "--version" => cli.show_version = true,
            "--weights" => cli.weights = Some(PathBuf::from(next_val(&mut it, "--weights")?)),
            "--dir" => cli.dir = Some(PathBuf::from(next_val(&mut it, "--dir")?)),
            "--once" => cli.once = Some(PathBuf::from(next_val(&mut it, "--once")?)),
            "--poll-ms" => cli.poll_ms = next_val(&mut it, "--poll-ms")?.parse().map_err(|_| "invalid --poll-ms")?,
            "--top-k" => cli.top_k = next_val(&mut it, "--top-k")?.parse().map_err(|_| "invalid --top-k")?,
            "--log-jsonl" => cli.log_jsonl = Some(PathBuf::from(next_val(&mut it, "--log-jsonl")?)),
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    cli.top_k = cli.top_k.max(1);
    Ok(cli)
}

fn next_val(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("missing value for {flag}"))
}

fn print_help() {
    println!(
        "balatro-coach-helper {VERSION}\n\
         Standalone SP320M ONNX helper for BalatroCoach Steamodded mod.\n\n\
         USAGE:\n  balatro-coach-helper [OPTIONS]\n\n\
         OPTIONS:\n\
           --weights <path>     ONNX model path (env: BALATRO_COACH_WEIGHTS)\n\
           --dir <path>         BalatroCoach save dir (auto-detected if omitted)\n\
           --once <json_path>   Score one public_hand.json, print policy_hint.json, exit\n\
           --poll-ms <u64>      Poll interval in ms (default: 150)\n\
           --top-k <usize>      Max recommendations to return (default: 3)\n\
           --log-jsonl <path>   Append scored hints as JSONL\n\
           -h, --help           Show this help\n\
           -V, --version        Show version"
    );
}

fn resolve_weights(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(p) = explicit { return Ok(p); }
    if let Ok(v) = env::var("BALATRO_COACH_WEIGHTS") {
        if !v.trim().is_empty() { return Ok(PathBuf::from(v)); }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(cand) = exe.parent().map(|d| d.join(WEIGHTS_NAME)) {
            if cand.exists() { return Ok(cand); }
        }
    }
    let cwd = PathBuf::from(WEIGHTS_NAME);
    if cwd.exists() { return Ok(cwd); }
    Err(format!("ONNX weights not found; pass --weights <path> or set BALATRO_COACH_WEIGHTS (default: {WEIGHTS_NAME})"))
}

fn detect_coach_dir() -> PathBuf {
    let home = env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        if let Some(h) = &home { return h.join("Library/Application Support/Balatro/BalatroCoach"); }
    }
    if cfg!(target_os = "windows") {
        if let Some(a) = env::var_os("APPDATA") { return PathBuf::from(a).join("Balatro/BalatroCoach"); }
    }
    if let Some(h) = &home {
        let proton = h.join(".local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/BalatroCoach");
        let linux = h.join(".local/share/love/Balatro/BalatroCoach");
        if proton.parent().is_some_and(Path::exists) && !linux.exists() { return proton; }
        return linux;
    }
    PathBuf::from("BalatroCoach")
}

fn score_raw(policy: &mut Option<OnnxPolicy>, weights: &Option<PathBuf>, raw: &str, top_k: usize) -> Result<Value, String> {
    let payload: Value = serde_json::from_str(raw).map_err(|e| format!("invalid json: {e}"))?;
    if is_round_eval(&payload) {
        return Ok(format_cash_out(raw, &payload));
    }
    if policy.is_none() {
        let wp = resolve_weights(weights.clone())?;
        *policy = Some(OnnxPolicy::load(&wp)?);
    }
    let bundle = match build_from_public_json(&payload) {
        Ok(b) => b,
        Err(e) => return Ok(format_unsupported(raw, &payload, &e)),
    };
    let res = match advise(policy.as_mut().unwrap(), &bundle, top_k) {
        Ok(r) => r,
        Err(e) => return Ok(format_unsupported(raw, &payload, &e)),
    };
    Ok(format_advice(&res, &payload, raw))
}

fn append_jsonl(path: &Path, hint: &Value) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        if let Ok(line) = serde_json::to_string(hint) {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    if cli.show_help { print_help(); return Ok(()); }
    if cli.show_version { println!("balatro-coach-helper {VERSION}"); return Ok(()); }

    let mut policy: Option<OnnxPolicy> = None;
    if let Some(path) = cli.once {
        let raw = fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let hint = score_raw(&mut policy, &cli.weights, &raw, cli.top_k)?;
        if let Some(log) = &cli.log_jsonl { append_jsonl(log, &hint); }
        println!("{}", serde_json::to_string_pretty(&hint).map_err(|e| e.to_string())?);
        return Ok(());
    }

    let wp = resolve_weights(cli.weights.clone())?;
    policy = Some(OnnxPolicy::load(&wp)?);
    let dir = cli.dir.unwrap_or_else(detect_coach_dir);
    let hand_path = dir.join("public_hand.json");
    eprintln!("balatro-coach-helper {VERSION}: watching {}", hand_path.display());

    let mut last_mtime: Option<SystemTime> = None;
    let mut last_raw = String::new();
    let sleep_dur = Duration::from_millis(cli.poll_ms.max(10));
    loop {
        if let Ok(meta) = fs::metadata(&hand_path) {
            let mt = meta.modified().ok();
            if mt != last_mtime || last_raw.is_empty() {
                if let Ok(raw) = fs::read_to_string(&hand_path) {
                    if !raw.trim().is_empty() && raw != last_raw {
                        match score_raw(&mut policy, &cli.weights, &raw, cli.top_k) {
                            Ok(hint) => {
                                if let Err(e) = write_hint_atomic(&dir, &hint) {
                                    eprintln!("write error: {e}");
                                } else {
                                    if let Some(log) = &cli.log_jsonl { append_jsonl(log, &hint); }
                                    last_raw = raw;
                                    last_mtime = mt;
                                }
                            }
                            Err(e) => eprintln!("skipping invalid snapshot: {e}"),
                        }
                    } else {
                        last_mtime = mt;
                    }
                }
            }
        }
        thread::sleep(sleep_dur);
    }
}

fn main() -> ExitCode {
    match parse_args().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("error: {e}"); ExitCode::FAILURE }
    }
}
