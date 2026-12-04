//! Running the system tools every backend relies on.

use std::fmt;
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
pub struct Error {
    pub command: String,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.command, self.message)
    }
}

impl std::error::Error for Error {}

impl Error {
    pub fn new(command: &str, message: impl Into<String>) -> Self {
        Error { command: command.to_string(), message: message.into() }
    }
}

/// Run `program args...` (no shell) and return its stdout.
/// Fails if it can't start or exits non-zero (stderr becomes the message).
pub fn run<S: AsRef<str>>(program: &str, args: &[S]) -> Result<String, Error> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    let name = format!("{program} {}", args.first().copied().unwrap_or_default()).trim().to_string();
    let out = Command::new(program)
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::new(&name, e.to_string()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else if !stdout.is_empty() { stdout } else { out.status.to_string() };
        return Err(Error::new(&name, msg));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Start `program args...` in the background, detached from our stdio
pub fn spawn<S: AsRef<str>>(program: &str, args: &[S]) -> Result<std::process::Child, Error> {
    let args: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    Command::new(program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::new(program, e.to_string()))
}
