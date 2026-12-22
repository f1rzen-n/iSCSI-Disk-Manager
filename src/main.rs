#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod controller;
mod model;
mod powershell;
mod ui;

use anyhow::{Context, Result};
use config::{load, load_or_create, AppPaths};
use std::path::{Path, PathBuf};

const APP_TITLE: &str = "iSCSI-Disk-Manager-WS";
const APP_VERSION: &str = "1.0.1";

fn main() {
    if let Err(error) = run() {
        log::error!("{error:#}");
        let _ = rfd::MessageDialog::new()
            .set_title(APP_TITLE)
            .set_description(format!("{error:#}"))
            .set_level(rfd::MessageLevel::Error)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

fn run() -> Result<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments
        .get(1)
        .is_some_and(|argument| argument == "--check-config")
    {
        init_logging(None)?;
        let path = arguments
            .get(2)
            .map_or_else(|| PathBuf::from("config.json"), PathBuf::from);
        let config = load(&path)?;
        println!(
            "Конфигурация корректна: {} групп, {} клиентов",
            config.disk_groups.len(),
            config
                .disk_groups
                .iter()
                .map(|group| group.clients.len())
                .sum::<usize>()
        );
        return Ok(());
    }

    let paths = AppPaths::portable()?;
    init_logging(Some(&paths.log))?;
    elevate_if_needed()?;
    let config = load_or_create(&paths.config)?;
    log::info!("Запуск {APP_TITLE} v{APP_VERSION}");

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(format!("{APP_TITLE} (v{APP_VERSION})"))
        .with_inner_size([1100.0, 700.0])
        .with_min_inner_size([820.0, 520.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let ui_paths = paths.clone();
    eframe::run_native(
        APP_TITLE,
        native_options,
        Box::new(move |creation_context| {
            Ok(Box::new(ui::IscsiApp::new(
                creation_context,
                config,
                ui_paths,
            )))
        }),
    )
    .map_err(|error| anyhow::anyhow!("Ошибка GUI: {error}"))?;
    Ok(())
}

fn load_app_icon() -> Option<eframe::egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/app_icon_256.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

fn init_logging(log_path: Option<&Path>) -> Result<()> {
    let dispatch = fern::Dispatch::new()
        .format(|output, message, record| {
            output.finish(format_args!(
                "{} - {} - {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                record.level(),
                message
            ))
        })
        .level(log::LevelFilter::Info)
        .chain(std::io::stdout());
    let dispatch = match log_path {
        Some(path) => {
            dispatch.chain(fern::log_file(path).context("Не удалось открыть файл журнала")?)
        }
        None => dispatch,
    };
    dispatch
        .apply()
        .context("Не удалось инициализировать журналирование")?;
    Ok(())
}

#[cfg(windows)]
fn elevate_if_needed() -> Result<()> {
    use std::ffi::OsStr;
    use std::iter::once;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};

    if unsafe { IsUserAnAdmin() } != 0 {
        return Ok(());
    }

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(once(0)).collect()
    }
    fn quote(argument: &OsStr) -> String {
        let value = argument.to_string_lossy();
        format!("\"{}\"", value.replace('"', "\\\""))
    }

    let executable = std::env::current_exe()?;
    let parameters = std::env::args_os()
        .skip(1)
        .map(|argument| quote(&argument))
        .collect::<Vec<_>>()
        .join(" ");
    let working_directory = std::env::current_dir()?;
    let operation = wide(OsStr::new("runas"));
    let executable_wide = wide(executable.as_os_str());
    let parameters_wide = wide(OsStr::new(&parameters));
    let directory_wide = wide(working_directory.as_os_str());
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            executable_wide.as_ptr(),
            parameters_wide.as_ptr(),
            directory_wide.as_ptr(),
            1,
        )
    } as isize;
    if result <= 32 {
        anyhow::bail!(
            "Не удалось перезапустить приложение с правами администратора (код {result})"
        );
    }
    std::process::exit(0);
}

#[cfg(not(windows))]
fn elevate_if_needed() -> Result<()> {
    anyhow::bail!("Управление iSCSI и VHDX поддерживается только в Windows Server")
}
