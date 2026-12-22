use crate::config::{disk_key, save_autoupdate, AppConfig, AppPaths};
use crate::model::{AppState, DiskState, DiskStatus, NetworkStatus, SharedState};
use crate::powershell::{ping, PowerShell};
use anyhow::{anyhow, Context, Result};
use chrono::Local;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Controller {
    pub state: SharedState,
    settings: AppConfig,
    paths: Arc<AppPaths>,
    autoupdate_settings: Arc<Mutex<HashMap<String, bool>>>,
    stop: Arc<AtomicBool>,
    running: Arc<Mutex<HashSet<usize>>>,
    powershell: PowerShell,
}

impl Controller {
    pub fn new(config: AppConfig, paths: AppPaths) -> Self {
        let autoupdate = crate::config::load_autoupdate(&paths.autoupdate);
        let state = Arc::new(Mutex::new(AppState::new(&config, &autoupdate)));
        let controller = Self {
            state,
            settings: config,
            paths: Arc::new(paths),
            autoupdate_settings: Arc::new(Mutex::new(autoupdate)),
            stop: Arc::new(AtomicBool::new(false)),
            running: Arc::new(Mutex::new(HashSet::new())),
            powershell: PowerShell,
        };
        controller.start_background_threads();
        controller
    }

    pub fn snapshot(&self) -> AppState {
        self.state.lock().expect("state mutex poisoned").clone()
    }

    pub fn is_busy(&self) -> bool {
        !self
            .running
            .lock()
            .expect("running mutex poisoned")
            .is_empty()
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn ready_disk_ids(&self) -> Vec<usize> {
        let state = self.state.lock().expect("state mutex poisoned");
        state
            .computers
            .iter()
            .filter(|computer| computer.net_status == NetworkStatus::Offline)
            .flat_map(|computer| computer.disk_ids.iter())
            .filter_map(|id| state.disks.get(*id))
            .filter(|disk| {
                disk.autoupdate && !disk.updated_this_offline && disk.status == DiskStatus::Ready
            })
            .map(|disk| disk.id)
            .collect()
    }

    pub fn set_status(&self, message: impl Into<String>) {
        let message = message.into();
        let timestamped = format!("[{}] {message}", Local::now().format("%H:%M:%S"));
        self.state.lock().expect("state mutex poisoned").status_bar = timestamped;
        log::info!("Статус: {message}");
    }

    pub fn toggle_autoupdate(&self, id: usize) -> Result<bool> {
        let (path, current) = {
            let state = self.state.lock().expect("state mutex poisoned");
            let disk = state.disk(id).context("Диск не найден")?;
            (disk.vhdx_path.clone(), disk.autoupdate)
        };
        let enabled = !current;
        let key = disk_key(&path);
        {
            let mut settings = self
                .autoupdate_settings
                .lock()
                .expect("settings mutex poisoned");
            settings.insert(key.clone(), enabled);
            if let Err(error) = save_autoupdate(&self.paths.autoupdate, &settings) {
                settings.insert(key, current);
                return Err(error);
            }
        }
        let name = {
            let mut state = self.state.lock().expect("state mutex poisoned");
            let disk = state.disks.get_mut(id).context("Диск не найден")?;
            disk.autoupdate = enabled;
            disk.vhdx_path.clone()
        };
        self.set_status(format!(
            "Автообновление для {} {}",
            name.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("диска"),
            if enabled { "ВКЛ" } else { "ВЫКЛ" }
        ));
        Ok(enabled)
    }

    pub fn start_recreate(&self, id: usize, manual: bool) -> bool {
        self.start_recreate_many(vec![id], manual)
    }

    pub fn start_recreate_many(&self, ids: Vec<usize>, manual: bool) -> bool {
        if ids.is_empty() || !self.reserve(&ids, "Начало процедуры пересоздания...")
        {
            return false;
        }
        if manual {
            let mut state = self.state.lock().expect("state mutex poisoned");
            for id in &ids {
                if let Some(disk) = state.disks.get_mut(*id) {
                    disk.updated_this_offline = false;
                }
            }
        }
        let controller = self.clone();
        thread::spawn(move || {
            let _guard = RunningGuard::new(ids.clone(), controller.running.clone());
            for id in ids {
                if controller.is_stopping() {
                    break;
                }
                if let Err(error) = controller.recreate_disk(id) {
                    log::error!("Ошибка пересоздания диска {id}: {error:#}");
                }
                interruptible_sleep(&controller.stop, Duration::from_secs(1));
            }
            controller.set_status("Пересоздание дисков завершено");
        });
        true
    }

    pub fn start_merge(&self, donor_id: usize) -> bool {
        let ids = {
            let state = self.state.lock().expect("state mutex poisoned");
            match state.disk(donor_id) {
                Some(disk) => state.group_disk_ids(&disk.group_name),
                None => return false,
            }
        };
        if !self.reserve(&ids, "Ожидание слияния родительского образа...")
        {
            return false;
        }
        let controller = self.clone();
        thread::spawn(move || {
            let _guard = RunningGuard::new(ids.clone(), controller.running.clone());
            if let Err(error) = controller.merge_group(donor_id, &ids) {
                log::error!("Ошибка слияния группы: {error:#}");
                controller.set_status(format!("Ошибка слияния: {error:#}"));
                let mut state = controller.state.lock().expect("state mutex poisoned");
                for id in &ids {
                    if let Some(disk) = state.disks.get_mut(*id) {
                        disk.status = DiskStatus::Error;
                        disk.info = short_error(&error);
                    }
                }
            }
        });
        true
    }

    fn reserve(&self, ids: &[usize], info: &str) -> bool {
        if self.is_stopping() {
            return false;
        }
        let mut running = self.running.lock().expect("running mutex poisoned");
        if ids.iter().any(|id| running.contains(id)) {
            self.set_status("Операция уже выполняется для выбранного диска или группы");
            return false;
        }
        let mut state = self.state.lock().expect("state mutex poisoned");
        if ids.iter().any(|id| *id >= state.disks.len()) {
            return false;
        }
        for id in ids {
            running.insert(*id);
            let disk = &mut state.disks[*id];
            disk.status = DiskStatus::Updating;
            disk.info = info.into();
        }
        true
    }

    fn recreate_disk(&self, id: usize) -> Result<()> {
        let disk = self
            .snapshot()
            .disks
            .get(id)
            .cloned()
            .context("Диск не найден")?;
        self.set_status(format!(
            "Пересоздание диска {} ({})",
            disk.vhdx_path.display(),
            disk.name
        ));
        log::info!(
            "[{} | {}] Запущено пересоздание",
            disk.name,
            disk.vhdx_path.display()
        );
        let result = self
            .powershell
            .detach(&disk.target_name, &disk.vhdx_path, false, &self.stop)
            .and_then(|_| {
                self.powershell.create(
                    &disk.target_name,
                    &disk.vhdx_path,
                    &disk.parent_image_path,
                    &self.stop,
                )
            });
        let size = if result.is_ok() {
            self.powershell.disk_size(&disk.vhdx_path, &self.stop)
        } else {
            self.snapshot().disks[id].size.clone()
        };
        let mut state = self.state.lock().expect("state mutex poisoned");
        let current = &mut state.disks[id];
        current.size = size;
        match result {
            Ok(()) => {
                current.status = DiskStatus::Ready;
                current.updated_this_offline = true;
                current.info = format!("Пересоздан {}", Local::now().format("%d.%m.%Y %H:%M:%S"));
                log::info!("[{}] Диск успешно пересоздан", disk.name);
                Ok(())
            }
            Err(error) => {
                current.status = DiskStatus::Error;
                current.info = short_error(&error);
                Err(error)
            }
        }
    }

    fn merge_group(&self, donor_id: usize, ids: &[usize]) -> Result<()> {
        let snapshot = self.snapshot();
        let donor = snapshot
            .disks
            .get(donor_id)
            .cloned()
            .context("Диск-донор не найден")?;
        let disks: Vec<DiskState> = ids
            .iter()
            .filter_map(|id| snapshot.disks.get(*id).cloned())
            .collect();
        self.set_status(format!(
            "Начато слияние родительского образа группы '{}'",
            donor.group_name
        ));

        for disk in &disks {
            let keep_file = disk.id == donor_id;
            self.powershell
                .detach(&disk.target_name, &disk.vhdx_path, keep_file, &self.stop)
                .with_context(|| format!("Отсоединение {}", disk.vhdx_path.display()))?;
        }

        self.set_status(format!(
            "[{}] Слияние VHDX-донора в родительский образ",
            donor.group_name
        ));
        self.powershell
            .merge(&donor.vhdx_path, &donor.parent_image_path, &self.stop)?;
        self.powershell.delete_file(&donor.vhdx_path, &self.stop)?;

        let mut failures = Vec::new();
        for disk in &disks {
            if self.is_stopping() {
                return Err(anyhow!("Слияние остановлено до восстановления всех дисков"));
            }
            self.set_status(format!(
                "[{}] Создание диска для {}",
                donor.group_name, disk.name
            ));
            {
                let mut state = self.state.lock().expect("state mutex poisoned");
                state.disks[disk.id].info = "Создание диска после слияния...".into();
            }
            match self.powershell.create(
                &disk.target_name,
                &disk.vhdx_path,
                &disk.parent_image_path,
                &self.stop,
            ) {
                Ok(()) => {
                    let size = self.powershell.disk_size(&disk.vhdx_path, &self.stop);
                    let mut state = self.state.lock().expect("state mutex poisoned");
                    let current = &mut state.disks[disk.id];
                    current.status = DiskStatus::Ready;
                    current.updated_this_offline = true;
                    current.size = size;
                    current.info = format!(
                        "Восстановлен от родительского образа {}",
                        Local::now().format("%H:%M:%S")
                    );
                }
                Err(error) => {
                    failures.push(format!("{}: {error:#}", disk.name));
                    let mut state = self.state.lock().expect("state mutex poisoned");
                    let current = &mut state.disks[disk.id];
                    current.status = DiskStatus::Error;
                    current.info = short_error(&error);
                }
            }
        }
        if failures.is_empty() {
            self.set_status(format!("Слияние группы '{}' завершено", donor.group_name));
            Ok(())
        } else {
            Err(anyhow!(
                "Не все диски восстановлены: {}",
                failures.join("; ")
            ))
        }
    }

    fn start_background_threads(&self) {
        let monitor = self.clone();
        thread::spawn(move || monitor.monitor_clients());
        let sizes = self.clone();
        thread::spawn(move || sizes.update_sizes_periodically());
    }

    fn monitor_clients(&self) {
        let threshold = self.settings.settings.ping_failure_threshold;
        let interval = Duration::from_secs(self.settings.settings.ping_interval_seconds);
        log::info!("Запущен мониторинг клиентов (интервал {interval:?}, порог {threshold})");
        while !self.is_stopping() {
            let computers = self.snapshot().computers;
            for computer_snapshot in computers {
                if self.is_stopping() {
                    break;
                }
                if computer_snapshot.disk_ids.iter().any(|id| {
                    self.running
                        .lock()
                        .expect("running mutex poisoned")
                        .contains(id)
                }) {
                    continue;
                }
                let online = match ping(&computer_snapshot.ip, &self.stop) {
                    Ok(online) => online,
                    Err(error) => {
                        if !self.is_stopping() {
                            log::error!("{error:#}");
                            let mut state = self.state.lock().expect("state mutex poisoned");
                            if let Some(computer) = state
                                .computers
                                .iter_mut()
                                .find(|item| item.ip == computer_snapshot.ip)
                            {
                                computer.net_status = NetworkStatus::Error;
                                computer.is_online = None;
                            }
                        }
                        continue;
                    }
                };
                let mut auto_start = Vec::new();
                {
                    let mut state = self.state.lock().expect("state mutex poisoned");
                    if let Some(computer_index) = state
                        .computers
                        .iter()
                        .position(|item| item.ip == computer_snapshot.ip)
                    {
                        let AppState {
                            computers, disks, ..
                        } = &mut *state;
                        let computer = &mut computers[computer_index];
                        if online {
                            computer.consecutive_failures = 0;
                            computer.is_online = Some(true);
                            if computer.net_status != NetworkStatus::Online {
                                log::info!(
                                    "Компьютер {} ({}) стал в сети",
                                    computer.name,
                                    computer.ip
                                );
                                computer.net_status = NetworkStatus::Online;
                                for id in &computer.disk_ids {
                                    let disk = &mut disks[*id];
                                    if disk.status != DiskStatus::Error
                                        && disk.status != DiskStatus::Updating
                                    {
                                        disk.status = DiskStatus::InUse;
                                        disk.info = "Клиент в сети. Диск активен.".into();
                                        disk.updated_this_offline = false;
                                    }
                                }
                            }
                        } else {
                            computer.consecutive_failures =
                                computer.consecutive_failures.saturating_add(1);
                            if computer.consecutive_failures >= threshold {
                                let changed = computer.net_status != NetworkStatus::Offline;
                                computer.net_status = NetworkStatus::Offline;
                                computer.is_online = Some(false);
                                if changed {
                                    log::info!(
                                        "Компьютер {} ({}) стал не в сети",
                                        computer.name,
                                        computer.ip
                                    );
                                }
                                for id in &computer.disk_ids {
                                    let disk = &mut disks[*id];
                                    if disk.status != DiskStatus::Error
                                        && disk.status != DiskStatus::Updating
                                    {
                                        disk.status = DiskStatus::Ready;
                                        disk.info =
                                            "Клиент не в сети. Готов к пересозданию.".into();
                                    }
                                    if disk.autoupdate
                                        && !disk.updated_this_offline
                                        && disk.status == DiskStatus::Ready
                                    {
                                        auto_start.push(*id);
                                    }
                                }
                            } else {
                                computer.net_status = NetworkStatus::Checking;
                                computer.is_online = None;
                            }
                        }
                    }
                }
                for id in auto_start {
                    self.start_recreate(id, false);
                }
            }
            interruptible_sleep(&self.stop, interval);
        }
    }

    fn update_sizes_periodically(&self) {
        let interval =
            Duration::from_secs(self.settings.settings.disk_size_update_interval_seconds);
        while !self.is_stopping() {
            let disks = self.snapshot().disks;
            for disk in disks {
                if self.is_stopping() {
                    break;
                }
                if self
                    .running
                    .lock()
                    .expect("running mutex poisoned")
                    .contains(&disk.id)
                {
                    continue;
                }
                let size = self.powershell.disk_size(&disk.vhdx_path, &self.stop);
                let mut state = self.state.lock().expect("state mutex poisoned");
                if let Some(current) = state.disks.get_mut(disk.id) {
                    current.size = size;
                }
            }
            interruptible_sleep(&self.stop, interval);
        }
    }
}

struct RunningGuard {
    ids: Vec<usize>,
    running: Arc<Mutex<HashSet<usize>>>,
}

impl RunningGuard {
    fn new(ids: Vec<usize>, running: Arc<Mutex<HashSet<usize>>>) -> Self {
        Self { ids, running }
    }
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        let mut running = self.running.lock().expect("running mutex poisoned");
        for id in &self.ids {
            running.remove(id);
        }
    }
}

fn interruptible_sleep(stop: &AtomicBool, duration: Duration) {
    let started = Instant::now();
    while started.elapsed() < duration && !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(100).min(duration.saturating_sub(started.elapsed())));
    }
}

fn short_error(error: &anyhow::Error) -> String {
    const MAX_CHARS: usize = 180;
    let text = format!("{error:#}");
    let short: String = text.chars().take(MAX_CHARS).collect();
    format!(
        "Ошибка: {short}{}",
        if text.chars().count() > MAX_CHARS {
            "…"
        } else {
            ""
        }
    )
}
