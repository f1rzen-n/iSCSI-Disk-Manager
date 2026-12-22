use crate::config::{disk_key, AppConfig};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub type SharedState = Arc<Mutex<AppState>>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NetworkStatus {
    Unknown,
    Checking,
    Online,
    Offline,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiskStatus {
    Unknown,
    InUse,
    Ready,
    Updating,
    Error,
}

#[derive(Clone, Debug)]
pub struct DiskState {
    pub id: usize,
    pub name: String,
    pub ip: String,
    pub target_name: String,
    pub vhdx_path: PathBuf,
    pub group_name: String,
    pub parent_image_path: PathBuf,
    pub autoupdate: bool,
    pub updated_this_offline: bool,
    pub status: DiskStatus,
    pub info: String,
    pub size: String,
}

#[derive(Clone, Debug)]
pub struct ComputerState {
    pub ip: String,
    pub name: String,
    pub disk_ids: Vec<usize>,
    pub net_status: NetworkStatus,
    pub is_online: Option<bool>,
    pub consecutive_failures: u32,
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub computers: Vec<ComputerState>,
    pub disks: Vec<DiskState>,
    pub status_bar: String,
}

impl AppState {
    pub fn new(config: &AppConfig, autoupdate: &HashMap<String, bool>) -> Self {
        let mut computers: Vec<ComputerState> = Vec::new();
        let mut disks = Vec::new();
        let mut computer_indices = HashMap::new();

        for group in &config.disk_groups {
            for client in &group.clients {
                let computer_index = *computer_indices
                    .entry(client.client_ip.clone())
                    .or_insert_with(|| {
                        computers.push(ComputerState {
                            ip: client.client_ip.clone(),
                            name: client.name.clone(),
                            disk_ids: Vec::new(),
                            net_status: NetworkStatus::Unknown,
                            is_online: None,
                            consecutive_failures: 0,
                        });
                        computers.len() - 1
                    });
                let id = disks.len();
                let enabled = autoupdate
                    .get(&disk_key(&client.vhdx_path))
                    .copied()
                    .unwrap_or(true);
                disks.push(DiskState {
                    id,
                    name: client.name.clone(),
                    ip: client.client_ip.clone(),
                    target_name: client.target_name.clone(),
                    vhdx_path: client.vhdx_path.clone(),
                    group_name: group.group_name.clone(),
                    parent_image_path: group.parent_image_path.clone(),
                    autoupdate: enabled,
                    updated_this_offline: false,
                    status: DiskStatus::Unknown,
                    info: "Ожидание данных...".into(),
                    size: "...".into(),
                });
                computers[computer_index].disk_ids.push(id);
            }
        }

        computers.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
        Self {
            computers,
            disks,
            status_bar: "Система активна".into(),
        }
    }

    pub fn disk(&self, id: usize) -> Option<&DiskState> {
        self.disks.get(id)
    }

    pub fn group_disk_ids(&self, group_name: &str) -> Vec<usize> {
        self.disks
            .iter()
            .filter(|disk| disk.group_name == group_name)
            .map(|disk| disk.id)
            .collect()
    }
}
