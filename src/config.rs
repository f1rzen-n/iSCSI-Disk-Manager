use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub _version: u32,
    pub settings: MonitorSettings,
    pub disk_groups: Vec<DiskGroup>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            _version: CONFIG_VERSION,
            settings: MonitorSettings::default(),
            disk_groups: vec![DiskGroup {
                group_name: "Базовая_группа".into(),
                parent_image_path: PathBuf::from(r"R:\Parent_Image.vhdx"),
                clients: vec![ClientConfig {
                    name: "Client 100".into(),
                    client_ip: "192.168.10.1".into(),
                    target_name: "100".into(),
                    vhdx_path: PathBuf::from(r"Z:\100.vhdx"),
                }],
            }],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorSettings {
    pub ping_interval_seconds: u64,
    pub ping_failure_threshold: u32,
    pub disk_size_update_interval_seconds: u64,
    pub language: String,
}

impl Default for MonitorSettings {
    fn default() -> Self {
        Self {
            ping_interval_seconds: 2,
            ping_failure_threshold: 2,
            disk_size_update_interval_seconds: 60,
            language: "ru".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskGroup {
    pub group_name: String,
    #[serde(alias = "gold_image_path")]
    pub parent_image_path: PathBuf,
    pub clients: Vec<ClientConfig>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientConfig {
    pub name: String,
    pub client_ip: String,
    pub target_name: String,
    pub vhdx_path: PathBuf,
}

#[derive(Clone, Debug)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub config: PathBuf,
    pub autoupdate: PathBuf,
    pub log: PathBuf,
}

impl AppPaths {
    pub fn portable() -> Result<Self> {
        let working_directory =
            std::env::current_dir().context("Не удалось определить рабочий каталог")?;
        if working_directory.join("config.json").is_file() {
            return Ok(Self::in_dir(working_directory));
        }
        let executable =
            std::env::current_exe().context("Не удалось определить путь к приложению")?;
        let data_dir = executable
            .parent()
            .context("Исполняемый файл не имеет родительского каталога")?
            .to_path_buf();
        Ok(Self::in_dir(data_dir))
    }

    pub fn in_dir(data_dir: PathBuf) -> Self {
        Self {
            config: data_dir.join("config.json"),
            autoupdate: data_dir.join("autoupdate_settings.json"),
            log: data_dir.join("iscsi_updater.log"),
            data_dir,
        }
    }
}

pub fn load_or_create(path: &Path) -> Result<AppConfig> {
    if !path.exists() {
        let config = AppConfig::default();
        save(path, &config)?;
        log::warn!("Создан файл конфигурации по умолчанию: {}", path.display());
        return Ok(config);
    }
    load(path)
}

pub fn load(path: &Path) -> Result<AppConfig> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("Не удалось прочитать {}", path.display()))?;
    let mut config: AppConfig =
        serde_json::from_str(&text).with_context(|| format!("Ошибка JSON в {}", path.display()))?;
    config.normalize();
    validate(&config)?;
    if config._version < CONFIG_VERSION {
        config._version = CONFIG_VERSION;
        save(path, &config)?;
    }
    Ok(config)
}

pub fn save(path: &Path, config: &AppConfig) -> Result<()> {
    validate(config)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Не удалось создать каталог {}", parent.display()))?;
    }
    let text =
        serde_json::to_string_pretty(config).context("Не удалось сериализовать конфигурацию")?;
    fs::write(path, text).with_context(|| format!("Не удалось сохранить {}", path.display()))?;
    log::info!("Конфигурация сохранена: {}", path.display());
    Ok(())
}

pub fn load_autoupdate(path: &Path) -> HashMap<String, bool> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|error| {
            log::error!("Ошибка загрузки {}: {error}", path.display());
            HashMap::new()
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(error) => {
            log::error!("Ошибка чтения {}: {error}", path.display());
            HashMap::new()
        }
    }
}

pub fn save_autoupdate(path: &Path, settings: &HashMap<String, bool>) -> Result<()> {
    let text = serde_json::to_string_pretty(settings)?;
    fs::write(path, text).with_context(|| format!("Не удалось сохранить {}", path.display()))?;
    Ok(())
}

pub fn disk_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

impl AppConfig {
    pub fn normalize(&mut self) {
        for group in &mut self.disk_groups {
            group.group_name = group.group_name.trim().to_owned();
            for client in &mut group.clients {
                client.name = client.name.trim().to_owned();
                client.client_ip = client.client_ip.trim().to_owned();
                client.target_name = client.target_name.trim().to_owned();
            }
        }
    }
}

pub fn validate(config: &AppConfig) -> Result<()> {
    if config.settings.ping_interval_seconds == 0
        || config.settings.ping_failure_threshold == 0
        || config.settings.disk_size_update_interval_seconds == 0
    {
        bail!("Параметры мониторинга должны быть положительными числами");
    }

    if !matches!(config.settings.language.as_str(), "ru" | "en") {
        bail!("Язык интерфейса должен быть 'ru' или 'en'");
    }

    let mut group_names = HashSet::new();
    let mut disk_paths = HashSet::new();
    for group in &config.disk_groups {
        if group.group_name.is_empty() {
            bail!("Имя группы не может быть пустым");
        }
        if !group_names.insert(group.group_name.to_lowercase()) {
            bail!("Имя группы '{}' должно быть уникальным", group.group_name);
        }
        validate_vhdx(&group.parent_image_path, "родительского образа")?;

        for client in &group.clients {
            if client.name.is_empty() || client.target_name.is_empty() {
                bail!(
                    "Имя клиента и имя iSCSI-цели обязательны в группе '{}'",
                    group.group_name
                );
            }
            client.client_ip.parse::<IpAddr>().with_context(|| {
                format!(
                    "Некорректный IP '{}' у клиента '{}'",
                    client.client_ip, client.name
                )
            })?;
            validate_vhdx(&client.vhdx_path, "разностного диска")?;
            if !disk_paths.insert(disk_key(&client.vhdx_path)) {
                bail!(
                    "Путь VHDX '{}' используется более одного раза",
                    client.vhdx_path.display()
                );
            }
        }
    }
    Ok(())
}

fn validate_vhdx(path: &Path, description: &str) -> Result<()> {
    if path.as_os_str().is_empty() {
        bail!("Путь к {description} не может быть пустым");
    }
    let is_vhdx = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("vhdx"));
    if !is_vhdx {
        bail!("Путь '{}' должен указывать на VHDX-файл", path.display());
    }
    Ok(())
}
