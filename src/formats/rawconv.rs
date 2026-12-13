//! Thermo .raw -> in-memory mzML via ThermoRawFileParser (CompOmics, Apache-2.0), run as an external program.
//! The converter writes mzML to its standard output (-s); we capture it in memory. Nothing is written to disk.
use crate::support::sha256::Sha256;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether `p` is called like the converter. Only files with this name are ever started.
fn is_converter_name(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .map(|n| {
            matches!(
                n.to_ascii_lowercase().as_str(),
                "thermorawfileparser.exe" | "thermorawfileparser.dll" | "thermorawfileparser"
            )
        })
        .unwrap_or(false)
}

/// Finds ThermoRawFileParser: the path from the preferences, `$THERMO_RAW_FILE_PARSER`, or a
/// `ThermoRawFileParser*` folder in the `tools` folder of the installation.
///
/// Neither the working directory nor `PATH` is searched. A program that is found there can be
/// planted by anybody who can put a file into a folder the user happens to start KvantX from
/// (binary planting). Only a file that is called like the converter is accepted.
pub fn find_trfp(user: &str) -> Option<PathBuf> {
    let user = user.trim().trim_matches('"');
    if !user.is_empty() {
        let p = PathBuf::from(user);
        return if p.is_file() && is_converter_name(&p) {
            Some(p)
        } else {
            None
        };
    }
    if let Some(v) = std::env::var_os("THERMO_RAW_FILE_PARSER") {
        let p = PathBuf::from(v);
        if p.is_file() && is_converter_name(&p) {
            return Some(p);
        }
    }
    let tools = crate::support::paths::install_root().join("tools");
    let mut dirs: Vec<PathBuf> = vec![tools.clone()];
    if let Ok(rd) = std::fs::read_dir(&tools) {
        let mut subs: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .map(|n| {
                            n.to_string_lossy()
                                .to_lowercase()
                                .starts_with("thermorawfileparser")
                        })
                        .unwrap_or(false)
            })
            .collect();
        subs.sort();
        subs.reverse();
        dirs.extend(subs);
    }
    for d in dirs {
        for n in [
            "ThermoRawFileParser.exe",
            "ThermoRawFileParser.dll",
            "ThermoRawFileParser",
        ] {
            let c = d.join(n);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

/// Streaming SHA-256 of a file (equals `Get-FileHash -Algorithm SHA256`).
pub fn hash_file(p: &Path) -> Result<String, String> {
    let mut h = Sha256::new();
    let mut fh = std::fs::File::open(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = fh.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(h.finish_hex());
        }
        h.update(&buf[..n]);
    }
}

/// Result of a conversion: the mzML text and a description of how it was made, for the audit trail.
pub struct Converted {
    pub mzml: Vec<u8>,
    pub detail: String,
}

/// Whether `exe` is a .NET library that has to be started through `dotnet`.
fn is_dll(exe: &Path) -> bool {
    exe.extension()
        .map(|x| x.eq_ignore_ascii_case("dll"))
        .unwrap_or(false)
}

/// dotnet.exe from the standard Windows install folder if present, else whatever is on PATH.
fn dotnet() -> PathBuf {
    if cfg!(windows) {
        for v in ["ProgramFiles", "ProgramW6432"] {
            if let Some(p) = std::env::var_os(v) {
                let c = PathBuf::from(p).join("dotnet").join("dotnet.exe");
                if c.is_file() {
                    return c;
                }
            }
        }
    }
    PathBuf::from("dotnet")
}

/// Command that starts the converter at `exe`, through `dotnet` for a `.dll`.
fn base_cmd(exe: &Path) -> Command {
    if is_dll(exe) {
        let mut c = Command::new(dotnet());
        c.arg(exe);
        c
    } else {
        Command::new(exe)
    }
}

/// Makes a converter process work in, and use for its own temporary files, the KvantX temporary folder instead of the system one.
fn confine_to_temp(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the console program must not open a window of its own
        cmd.creation_flags(0x0800_0000);
    }
    let work = crate::support::paths::temp_dir();
    cmd.current_dir(&work)
        .env("TMP", &work)
        .env("TEMP", &work)
        .env("TMPDIR", &work)
        .env("DOTNET_BUNDLE_EXTRACT_BASE_DIR", &work);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the console program must not open a window of its own for every file
        cmd.creation_flags(0x0800_0000);
    }
}

/// Runs: ThermoRawFileParser -i=<raw> -s -f=1 -L=1,2   (stdout, plain mzML, MS1+MS2 scans)
pub fn convert_in_memory(exe: &Path, raw: &Path) -> Result<Converted, String> {
    let mut cmd = base_cmd(exe);
    cmd.arg(format!("-i={}", raw.display()))
        .args(["-s", "-f=1", "-L=1,2"]);
    confine_to_temp(&mut cmd);
    let o = cmd.output().map_err(|e| {
        if is_dll(exe) {
            format!("could not start 'dotnet' to run {} ({}). Install the .NET 8 runtime (https://dotnet.microsoft.com/en-us/download/dotnet/8.0/runtime) and restart this app, or point the path box at a self-contained ThermoRawFileParser.exe.", exe.display(), e)
        } else {
            format!("could not start {} ({}). If this is a framework-dependent build it needs the .NET 8 runtime.", exe.display(), e)
        }
    })?;
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        let tail: Vec<&str> = err
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(5)
            .collect();
        return Err(format!(
            "ThermoRawFileParser failed: {}",
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        ));
    }
    let head = String::from_utf8_lossy(&o.stdout[..o.stdout.len().min(300)]).to_string();
    if !head.contains('<') {
        return Err(
            "unexpected converter output (not mzML); check `ThermoRawFileParser -h`".into(),
        );
    }
    let version = converter_version(exe).unwrap_or_else(|_| "unknown".into());
    let exe_hash = hash_file(exe).unwrap_or_else(|_| "n/a".into());
    Ok(Converted {
        mzml: o.stdout,
        detail: format!(
            "converter_sha256={} converter_version=[{}] cmd=[{:?}]",
            exe_hash, version, cmd
        ),
    })
}

/// Runs `cmd` and returns its exit status and at most 64 KiB of each output stream. The process is
/// killed after `seconds`; nothing is read from it beyond the limit.
fn run_limited(mut cmd: Command, seconds: u64) -> Result<(bool, Vec<u8>, Vec<u8>), String> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let (out, err) = match (child.stdout.take(), child.stderr.take()) {
        (Some(o), Some(e)) => (o, e),
        _ => return Err("the output of the program could not be captured".into()),
    };
    let t_out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out.take(64 * 1024).read_to_end(&mut buf);
        buf
    });
    let t_err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err.take(64 * 1024).read_to_end(&mut buf);
        buf
    });
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("no answer within {seconds} seconds"));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => return Err(e.to_string()),
        }
    };
    Ok((
        status.success(),
        t_out.join().unwrap_or_default(),
        t_err.join().unwrap_or_default(),
    ))
}

/// A short version text from the output of a converter: its first line, if that line is brief, has a
/// digit and does not look like usage text. Builds that do not know the option print their whole
/// usage text instead, which must never reach the user interface or a project.
#[must_use]
pub fn version_line(output: &str) -> Option<String> {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let first = *lines.first()?;
    let lower = first.to_lowercase();
    let looks_like_usage = lines.len() > 3
        || first.chars().count() > 80
        || lower.contains("usage")
        || lower.contains("option")
        || lower.starts_with('-');
    if looks_like_usage || !first.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(first.to_string())
}

/// Version of the converter (used by the preferences "Test" button and recorded with every import).
///
/// Asks with `--version` and then `-v`. A converter that starts but does not report a version gives
/// `Ok` with a note; one that cannot be started or does not answer within 20 seconds gives `Err`.
pub fn converter_version(exe: &Path) -> Result<String, String> {
    for flag in ["--version", "-v"] {
        let mut cmd = base_cmd(exe);
        cmd.arg(flag);
        confine_to_temp(&mut cmd);
        let (_, out, err) =
            run_limited(cmd, 20).map_err(|e| format!("could not run {}: {}", exe.display(), e))?;
        if let Some(v) = version_line(&String::from_utf8_lossy(&out))
            .or_else(|| version_line(&String::from_utf8_lossy(&err)))
        {
            return Ok(v);
        }
    }
    Ok("this build does not report its version".into())
}
