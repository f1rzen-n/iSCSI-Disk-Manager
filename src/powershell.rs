use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use wait_timeout::ChildExt;

const ENCODING_PREFIX: &str = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $OutputEncoding=[System.Text.Encoding]::UTF8; $ProgressPreference='SilentlyContinue'; ";

#[derive(Clone, Copy, Debug, Default)]
pub struct PowerShell;

impl PowerShell {
    pub fn run(
        self,
        script: &str,
        variables: &[(&str, &str)],
        timeout: Duration,
        stop: &AtomicBool,
    ) -> Result<String> {
        let encoded = encode_command(&format!(
            "{ENCODING_PREFIX}try {{ {script} }} catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}"
        ));
        let mut command = Command::new("powershell.exe");
        command
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
            ])
            .arg(encoded)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (name, value) in variables {
            command.env(name, value);
        }
        configure_no_window(&mut command);
        log::info!(
            "Выполнение PowerShell (таймаут {} с): {}",
            timeout.as_secs(),
            script
        );
        let output = wait_for_command(command, timeout, stop)?;
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            if !stdout.is_empty() {
                log::info!("PowerShell: {stdout}");
            }
            if !stderr.is_empty() && !stderr.starts_with("#< CLIXML") {
                log::warn!("PowerShell stderr: {stderr}");
            }
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            bail!(powershell_error_message(&stderr, &stdout))
        }
    }

    pub fn detach(
        self,
        target: &str,
        path: &Path,
        keep_file: bool,
        stop: &AtomicBool,
    ) -> Result<()> {
        let path = path.to_string_lossy().into_owned();
        let variables = [("ISCSI_TARGET", target), ("ISCSI_VHDX", path.as_str())];
        self.run(
            "Remove-IscsiVirtualDiskTargetMapping -TargetName $env:ISCSI_TARGET -Path $env:ISCSI_VHDX -ErrorAction SilentlyContinue; Remove-IscsiVirtualDisk -Path $env:ISCSI_VHDX -ErrorAction SilentlyContinue",
            &variables,
            Duration::from_secs(60),
            stop,
        ).context("Не удалось отсоединить iSCSI-диск")?;
        if !keep_file {
            self.run(
                "if (Test-Path -LiteralPath $env:ISCSI_VHDX) { Remove-Item -LiteralPath $env:ISCSI_VHDX -Force -ErrorAction Stop }",
                &variables,
                Duration::from_secs(30),
                stop,
            ).context("Не удалось удалить VHDX-файл")?;
        }
        Ok(())
    }

    pub fn create(self, target: &str, path: &Path, parent: &Path, stop: &AtomicBool) -> Result<()> {
        let path_string = path.to_string_lossy().into_owned();
        let parent_string = parent.to_string_lossy().into_owned();
        let variables = [
            ("ISCSI_TARGET", target),
            ("ISCSI_VHDX", path_string.as_str()),
            ("ISCSI_PARENT", parent_string.as_str()),
        ];
        self.run(
            "New-IscsiVirtualDisk -Path $env:ISCSI_VHDX -ParentPath $env:ISCSI_PARENT -ErrorAction Stop | Out-Null",
            &variables,
            Duration::from_secs(60),
            stop,
        ).context("Не удалось создать разностный диск")?;
        if let Err(error) = self.run(
            "Add-IscsiVirtualDiskTargetMapping -TargetName $env:ISCSI_TARGET -Path $env:ISCSI_VHDX -ErrorAction Stop | Out-Null",
            &variables,
            Duration::from_secs(30),
            stop,
        ) {
            let _ = self.run(
                "Remove-IscsiVirtualDisk -Path $env:ISCSI_VHDX -ErrorAction SilentlyContinue",
                &variables,
                Duration::from_secs(30),
                stop,
            );
            if let Err(cleanup_error) = self.delete_file(path, stop) {
                log::warn!("Не удалось удалить неподключённый VHDX: {cleanup_error:#}");
            }
            return Err(error).context("Не удалось привязать диск к iSCSI-цели");
        }
        Ok(())
    }

    pub fn merge(self, source: &Path, destination: &Path, stop: &AtomicBool) -> Result<()> {
        let source = source.to_string_lossy().into_owned();
        let destination = destination.to_string_lossy().into_owned();
        self.run(
            "Import-Module Hyper-V -ErrorAction Stop; Merge-VHD -Path $env:ISCSI_SOURCE -DestinationPath $env:ISCSI_DESTINATION -Force -ErrorAction Stop",
            &[("ISCSI_SOURCE", source.as_str()), ("ISCSI_DESTINATION", destination.as_str())],
            Duration::from_secs(36_000),
            stop,
        ).context("Ошибка Merge-VHD")?;
        Ok(())
    }

    pub fn delete_file(self, path: &Path, stop: &AtomicBool) -> Result<()> {
        let path = path.to_string_lossy().into_owned();
        self.run(
            "if (Test-Path -LiteralPath $env:ISCSI_VHDX) { Remove-Item -LiteralPath $env:ISCSI_VHDX -Force -ErrorAction Stop }",
            &[("ISCSI_VHDX", path.as_str())],
            Duration::from_secs(30),
            stop,
        ).context("Не удалось удалить VHDX-донор")?;
        Ok(())
    }

    pub fn disk_size(self, path: &Path, stop: &AtomicBool) -> String {
        if !path.is_file() {
            return "Файл не найден".into();
        }
        let path_string = path.to_string_lossy().into_owned();
        match self.run(
            "(Get-Item -LiteralPath $env:ISCSI_VHDX -ErrorAction Stop).Length",
            &[("ISCSI_VHDX", path_string.as_str())],
            Duration::from_secs(5),
            stop,
        ) {
            Ok(output) => match output.trim().parse::<u64>() {
                Ok(bytes) => format_size(bytes),
                Err(_) => "Ошибка (PS)".into(),
            },
            Err(error) => {
                log::warn!("Не удалось получить размер {}: {error:#}", path.display());
                "Ошибка (PS)".into()
            }
        }
    }
}

pub fn ping(ip: &str, stop: &AtomicBool) -> Result<bool> {
    let mut command = Command::new("ping.exe");
    command
        .args(["-n", "1", "-w", "1000"])
        .arg(ip)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    configure_no_window(&mut command);
    let output = wait_for_command(command, Duration::from_secs(3), stop)
        .with_context(|| format!("Ошибка ping {ip}"))?;
    Ok(output.status.success())
}

fn wait_for_command(command: Command, timeout: Duration, stop: &AtomicBool) -> Result<Output> {
    let mut command = command;
    let mut child = command
        .spawn()
        .context("Не удалось запустить системный процесс")?;
    let started = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Операция остановлена пользователем");
        }
        if child.wait_timeout(Duration::from_millis(200))?.is_some() {
            return child
                .wait_with_output()
                .context("Не удалось получить результат процесса");
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Превышен таймаут {} с", timeout.as_secs());
        }
    }
}

fn powershell_error_message(stderr: &str, stdout: &str) -> String {
    if stderr.starts_with("#< CLIXML") {
        let mut messages = Vec::new();
        let mut remainder = stderr;
        while let Some(start) = remainder.find("<S>") {
            let content = &remainder[start + 3..];
            let Some(end) = content.find("</S>") else {
                break;
            };
            let message = content[..end]
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&");
            let message = message.trim().to_owned();
            if !message.is_empty() {
                messages.push(message);
            }
            remainder = &content[end + 4..];
            if messages.len() == 3 {
                break;
            }
        }
        if !messages.is_empty() {
            return messages.join("; ");
        }
        return "PowerShell завершился с ошибкой без текстового описания".into();
    }
    if !stderr.is_empty() {
        stderr.to_owned()
    } else if !stdout.is_empty() {
        stdout.to_owned()
    } else {
        "PowerShell завершился с ошибкой".into()
    }
}

fn encode_command(script: &str) -> String {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    STANDARD.encode(utf16)
}

fn format_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let bytes_float = bytes as f64;
    if bytes_float >= GIB {
        format!("{:.2} GiB", bytes_float / GIB)
    } else if bytes_float >= MIB {
        format!("{:.2} MiB", bytes_float / MIB)
    } else if bytes_float >= KIB {
        format!("{:.2} KiB", bytes_float / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(windows)]
fn configure_no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn configure_no_window(_command: &mut Command) {}
