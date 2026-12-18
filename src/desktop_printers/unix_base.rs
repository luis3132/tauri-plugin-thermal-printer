use crate::error::Result;
use crate::models::print_job_request::PrinterInfo;
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Write};
use std::process::{Command, Output, Stdio};

/// Explains a missing `lp`/`lpstat` instead of a bare "No such file or directory".
fn explain_spawn_error(program: &str, err: Error) -> Error {
    if err.kind() == ErrorKind::NotFound {
        Error::new(
            ErrorKind::NotFound,
            format!("CUPS is not installed: `{}` command not found", program),
        )
    } else {
        err
    }
}

/// Error for a command that exited with a failure, with the reason it printed.
fn command_error(program: &str, output: &Output) -> Error {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason = stderr.trim();
    if reason.is_empty() {
        Error::other(format!("{} failed with {}", program, output.status))
    } else {
        Error::other(format!(
            "{} failed with {}: {}",
            program, output.status, reason
        ))
    }
}

fn lpstat(args: &[&str]) -> std::io::Result<String> {
    let output = Command::new("lpstat")
        .args(args)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .output()
        .map_err(|err| explain_spawn_error("lpstat", err))?;

    lpstat_stdout(output)
}

/// `lpstat` also exits with an error when there are simply no printers; only that case
/// is an empty list. Others (such as a stopped scheduler) are reported.
pub(crate) fn lpstat_stdout(output: Output) -> std::io::Result<String> {
    let no_printers = String::from_utf8_lossy(&output.stderr).contains("No destinations added");
    if !output.status.success() && output.stdout.is_empty() && !no_printers {
        return Err(command_error("lpstat", &output));
    }

    String::from_utf8(output.stdout).map_err(|e| Error::new(ErrorKind::InvalidData, e))
}

pub fn get_printers_info() -> Result<Vec<PrinterInfo>> {
    let statuses = get_printer_statuses()?;
    let devices = get_printer_devices()?;

    let printers = statuses
        .into_iter()
        .filter_map(|(name, status)| {
            devices
                .get(&name)
                .map(|(interface_type, identifier)| PrinterInfo {
                    name,
                    interface_type: interface_type.clone(),
                    identifier: identifier.clone(),
                    status,
                })
        })
        .collect();

    Ok(printers)
}

fn get_printer_statuses() -> Result<HashMap<String, String>> {
    let stdout = lpstat(&["-p"])?;

    let statuses = stdout
        .lines()
        .filter(|line| line.starts_with("printer "))
        .filter_map(parse_printer_status)
        .collect();

    Ok(statuses)
}

fn get_printer_devices() -> Result<HashMap<String, (String, String)>> {
    let stdout = lpstat(&["-v"])?;

    let devices = stdout
        .lines()
        .filter(|line| line.starts_with("device for "))
        .filter_map(parse_device_line)
        .collect();

    Ok(devices)
}

fn parse_printer_status(line: &str) -> Option<(String, String)> {
    // "printer <name> is idle/printing/disabled ..."
    let rest = line.strip_prefix("printer ")?;
    let (name, status_part) = rest.split_once(" is ")?;

    let status = match () {
        _ if status_part.contains("idle") => "idle",
        _ if status_part.contains("printing") => "printing",
        _ if status_part.contains("disabled") => "disabled",
        _ => "unknown",
    };

    Some((name.trim().to_string(), status.to_string()))
}

fn parse_device_line(line: &str) -> Option<(String, (String, String))> {
    // "device for <name>: <interface>:<identifier>"
    let rest = line.strip_prefix("device for ")?;
    let (name, device) = rest.split_once(": ")?;
    let (interface_type, identifier) = device.split_once(':')?;

    Some((
        name.trim().to_string(),
        (
            interface_type.trim().to_string(),
            identifier.trim().to_string(),
        ),
    ))
}

pub fn print_raw_data(printer_name: &str, data: &[u8]) -> std::io::Result<()> {
    let mut command = Command::new("lp");
    command.args(["-d", printer_name, "-o", "raw"]);
    pipe_to_command(command, data)
}

/// Runs `command` with `data` on its stdin and waits for it to finish.
pub(crate) fn pipe_to_command(mut command: Command, data: &[u8]) -> std::io::Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| explain_spawn_error(&program, err))?;

    // Not returned yet: if the command gave up early this is just "Broken pipe", and the
    // real reason is in its stderr. The pipe closes here, so the command sees the end.
    let written = match child.stdin.take() {
        Some(mut stdin) => stdin.write_all(data),
        None => Err(Error::new(ErrorKind::BrokenPipe, "Failed to open stdin")),
    };

    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(command_error(&program, &output));
    }
    written
}
