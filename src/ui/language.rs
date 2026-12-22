use crate::model::{DiskStatus, NetworkStatus};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Language {
    Ru,
    En,
}

impl Language {
    pub(crate) fn from_code(code: &str) -> Self {
        match code {
            "en" => Self::En,
            _ => Self::Ru,
        }
    }

    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }

    pub(crate) fn tr(self, key: &'static str) -> &'static str {
        match (self, key) {
            (_, "app_title") => "iSCSI-Disk-Manager-WS",
            (Ru, "management") => "УПРАВЛЕНИЕ",
            (En, "management") => "MANAGEMENT",
            (Ru, "application") => "ПРИЛОЖЕНИЕ",
            (En, "application") => "APPLICATION",
            (Ru, "recreate_ready") => "Пересоздать готовые",
            (En, "recreate_ready") => "Recreate ready",
            (Ru, "settings") => "Настройки",
            (En, "settings") => "Settings",
            (Ru, "restart") => "Перезапуск",
            (En, "restart") => "Restart",
            (Ru, "about") => "О программе",
            (En, "about") => "About",
            (Ru, "support_project") => "Поддержать проект",
            (En, "support_project") => "Support project",
            (Ru, "exit") => "Выход",
            (En, "exit") => "Exit",
            (Ru, "version") => "ВЕРСИЯ",
            (En, "version") => "VERSION",
            (Ru, "clients_disks") => "Клиенты и диски",
            (En, "clients_disks") => "Clients and disks",
            (Ru, "infrastructure_subtitle") => "Состояние iSCSI-инфраструктуры в реальном времени",
            (En, "infrastructure_subtitle") => "Real-time iSCSI infrastructure status",
            (Ru, "clients") => "КЛИЕНТЫ",
            (En, "clients") => "CLIENTS",
            (Ru, "online") => "В СЕТИ",
            (En, "online") => "ONLINE",
            (Ru, "offline") => "НЕ В СЕТИ",
            (En, "offline") => "OFFLINE",
            (Ru, "ready_disks") => "ГОТОВО ДИСКОВ",
            (En, "ready_disks") => "DISKS READY",
            (Ru, "no_clients") => "Нет настроенных клиентов",
            (En, "no_clients") => "No clients configured",
            (Ru, "no_clients_hint") => "Добавьте группу VHDX и первого клиента в настройках",
            (En, "no_clients_hint") => "Add a VHDX group and your first client in Settings",
            (Ru, "monitoring_active") => "Мониторинг активен",
            (En, "monitoring_active") => "Monitoring active",
            (Ru, "operation_active") => "Выполняется операция",
            (En, "operation_active") => "Operation in progress",
            (Ru, "recreate") => "Пересоздать",
            (En, "recreate") => "Recreate",
            (Ru, "merge") => "Слияние",
            (En, "merge") => "Merge",
            (Ru, "automatic") => "Автоматически",
            (En, "automatic") => "Automatic",
            (Ru, "confirm") => "Подтвердить",
            (En, "confirm") => "Confirm",
            (Ru, "cancel") => "Отмена",
            (En, "cancel") => "Cancel",
            (Ru, "close") => "Закрыть",
            (En, "close") => "Close",
            (Ru, "message") => "Сообщение",
            (En, "message") => "Message",
            (Ru, "busy_exit") => "Дождитесь завершения активных операций перед выходом",
            (En, "busy_exit") => "Wait for active operations to finish before exiting",
            (Ru, "busy_restart") => "Дождитесь завершения активных операций перед перезапуском",
            (En, "busy_restart") => "Wait for active operations to finish before restarting",
            (Ru, "no_ready_disks") => "Сейчас нет готовых дисков. Клиент должен быть не в сети, а диск — иметь включённый автоматический режим.",
            (En, "no_ready_disks") => "No disks are ready. The client must be offline and automatic recreation must be enabled.",
            (Ru, "restart_failed") => "Не удалось перезапустить приложение",
            (En, "restart_failed") => "Failed to restart the application",
            (Ru, "recreate_title") => "Пересоздание разностного диска",
            (En, "recreate_title") => "Recreate differencing disk",
            (Ru, "mass_recreate_title") => "Массовое пересоздание",
            (En, "mass_recreate_title") => "Mass recreation",
            (Ru, "restart_title") => "Перезапуск приложения",
            (En, "restart_title") => "Restart application",
            (Ru, "restart_body") => "Перезапустить iSCSI-Disk-Manager-WS?",
            (En, "restart_body") => "Restart iSCSI-Disk-Manager-WS?",
            (Ru, "merge_title") => "Слияние группы",
            (En, "merge_title") => "Merge group",
            (Ru, "configuration") => "Конфигурация",
            (En, "configuration") => "Configuration",
            (Ru, "configuration_subtitle") => "Изменения вступят в силу после перезапуска",
            (En, "configuration_subtitle") => "Changes take effect after restart",
            (Ru, "save_restart") => "Сохранить и перезапустить",
            (En, "save_restart") => "Save and restart",
            (Ru, "close_no_save") => "Закрыть без сохранения",
            (En, "close_no_save") => "Close without saving",
            (Ru, "monitoring") => "Мониторинг",
            (En, "monitoring") => "Monitoring",
            (Ru, "monitoring_subtitle") => "Интервалы опроса и обновления сведений",
            (En, "monitoring_subtitle") => "Polling and information update intervals",
            (Ru, "ping_interval") => "Интервал опроса Ping, секунды",
            (En, "ping_interval") => "Ping interval, seconds",
            (Ru, "ping_threshold") => "Порог ошибок Ping",
            (En, "ping_threshold") => "Ping failure threshold",
            (Ru, "size_interval") => "Обновление размера диска, секунды",
            (En, "size_interval") => "Disk size update interval, seconds",
            (Ru, "seconds_short") => " с",
            (En, "seconds_short") => " s",
            (Ru, "attempts_short") => " попытки",
            (En, "attempts_short") => " attempts",
            (Ru, "groups_vhdx") => "Группы VHDX",
            (En, "groups_vhdx") => "VHDX groups",
            (Ru, "groups_subtitle") => "Родительские образы, iSCSI-цели и клиенты",
            (En, "groups_subtitle") => "Parent images, iSCSI targets and clients",
            (Ru, "add_group") => "+ Добавить группу",
            (En, "add_group") => "+ Add group",
            (Ru, "add_client") => "+ Добавить клиента",
            (En, "add_client") => "+ Add client",
            (Ru, "delete_group") => "Удалить группу",
            (En, "delete_group") => "Delete group",
            (Ru, "delete_client") => "Удалить клиента",
            (En, "delete_client") => "Delete client",
            (Ru, "no_groups") => "Группы пока не добавлены",
            (En, "no_groups") => "No groups added yet",
            (Ru, "group") => "Группа",
            (En, "group") => "Group",
            (Ru, "name") => "Название",
            (En, "name") => "Name",
            (Ru, "parent_vhdx") => "Родительский VHDX",
            (En, "parent_vhdx") => "Parent VHDX",
            (Ru, "browse") => "Обзор…",
            (En, "browse") => "Browse…",
            (Ru, "choose_vhdx") => "Выбрать VHDX",
            (En, "choose_vhdx") => "Choose VHDX",
            (Ru, "client_name") => "Имя клиента",
            (En, "client_name") => "Client name",
            (Ru, "ip_address") => "IP-адрес",
            (En, "ip_address") => "IP address",
            (Ru, "iscsi_target") => "iSCSI-цель",
            (En, "iscsi_target") => "iSCSI target",
            (Ru, "vhdx_file") => "VHDX-файл",
            (En, "vhdx_file") => "VHDX file",
            (Ru, "capabilities") => "Возможности",
            (En, "capabilities") => "Capabilities",
            (Ru, "system_requirements") => "Системные требования",
            (En, "system_requirements") => "System requirements",
            (Ru, "developer") => "Разработчик",
            (En, "developer") => "Developer",
            (Ru, "windows_server") => "WS — версия для Windows Server",
            (En, "windows_server") => "WS — Windows Server edition",
            (Ru, "app_description") => "Централизованное управление физическими iSCSI-клиентами с загрузкой из разностных VHDX-дисков.",
            (En, "app_description") => "Centralized management of physical iSCSI clients booting from differencing VHDX disks.",
            (Ru, "feature_monitoring") => "Мониторинг доступности клиентов в реальном времени",
            (En, "feature_monitoring") => "Real-time client availability monitoring",
            (Ru, "feature_recreate") => "Автоматическое пересоздание дисков после отключения",
            (En, "feature_recreate") => "Automatic disk recreation after client disconnect",
            (Ru, "feature_merge") => "Слияние изменений с родительским VHDX-образом",
            (En, "feature_merge") => "Merge changes into the parent VHDX image",
            (Ru, "feature_edit") => "Редактирование групп, целей и клиентских дисков",
            (En, "feature_edit") => "Edit groups, targets and client disks",
            (Ru, "req_server") => "Windows Server с компонентами Hyper-V и iSCSI Target Server",
            (En, "req_server") => "Windows Server with Hyper-V and iSCSI Target Server",
            (Ru, "req_modules") => "Модули PowerShell Hyper-V и IscsiTarget",
            (En, "req_modules") => "Hyper-V and IscsiTarget PowerShell modules",
            (Ru, "req_admin") => "Запуск с правами администратора",
            (En, "req_admin") => "Run as administrator",
            (Ru, "req_iscsi") => "Предварительно настроенные iSCSI Target и Initiator",
            (En, "req_iscsi") => "Preconfigured iSCSI Target and Initiator",
            (Ru, "support_title") => "Поддержка проекта",
            (En, "support_title") => "Project support",
            (Ru, "support_heading") => "Поддержать развитие",
            (En, "support_heading") => "Support development",
            (Ru, "donation_notice") => "Программа бесплатна. Перевод является добровольным пожертвованием и не даёт дополнительных функций, услуг, лицензий или преимуществ.",
            (En, "donation_notice") => "The application is free. Donations are voluntary and provide no additional features, services, licenses or benefits.",
            (Ru, "donation_comment") => "Комментарий к платежу: «Дар» или «Добровольное пожертвование на развитие».",
            (En, "donation_comment") => "Payment comment: “Gift” or “Voluntary donation for development”.",
            (Ru, "open_donation") => "Открыть DonationAlerts",
            (En, "open_donation") => "Open DonationAlerts",
            (Ru, "qr_donation") => "QR-код DonationAlerts",
            (En, "qr_donation") => "DonationAlerts QR code",
            (Ru, "open_github") => "GitHub автора",
            (En, "open_github") => "Author's GitHub",
            (Ru, "terminal") => "Лог",
            (En, "terminal") => "Log",
            (Ru, "terminal_hint") => "Журнал событий приложения",
            (En, "terminal_hint") => "Application event log",
            (Ru, "back_to_clients") => "Клиенты и диски",
            (En, "back_to_clients") => "Clients and disks",
            (Ru, "copy_log") => "Копировать лог",
            (En, "copy_log") => "Copy log",
            (Ru, "log_copied") => "Лог скопирован в буфер обмена",
            (En, "log_copied") => "Log copied to clipboard",
            (Ru, "clear") => "Очистить",
            (En, "clear") => "Clear",
            (Ru, "log_empty") => "Журнал пуст",
            (En, "log_empty") => "Log is empty",
            (_, other) => other,
        }
    }

    pub(crate) fn network_status(self, status: NetworkStatus) -> &'static str {
        match (self, status) {
            (Ru, NetworkStatus::Unknown) => "Неизвестно",
            (En, NetworkStatus::Unknown) => "Unknown",
            (Ru, NetworkStatus::Checking) => "Проверка сети",
            (En, NetworkStatus::Checking) => "Checking network",
            (Ru, NetworkStatus::Online) => "В сети",
            (En, NetworkStatus::Online) => "Online",
            (Ru, NetworkStatus::Offline) => "Не в сети",
            (En, NetworkStatus::Offline) => "Offline",
            (Ru, NetworkStatus::Error) => "Ошибка мониторинга",
            (En, NetworkStatus::Error) => "Monitoring error",
        }
    }

    pub(crate) fn disk_status(self, status: DiskStatus) -> &'static str {
        match (self, status) {
            (Ru, DiskStatus::Unknown) => "Неизвестно",
            (En, DiskStatus::Unknown) => "Unknown",
            (Ru, DiskStatus::InUse) => "Используется",
            (En, DiskStatus::InUse) => "In use",
            (Ru, DiskStatus::Ready) => "Готов к пересозданию",
            (En, DiskStatus::Ready) => "Ready to recreate",
            (Ru, DiskStatus::Updating) => "Идёт обновление",
            (En, DiskStatus::Updating) => "Updating",
            (Ru, DiskStatus::Error) => "Ошибка",
            (En, DiskStatus::Error) => "Error",
        }
    }

    pub(crate) fn disk_info(self, text: &str) -> String {
        let translated = match text {
            "Ожидание данных..." if self == En => "Waiting for data...".into(),
            "Клиент в сети. Диск активен." if self == En => {
                "Client online. Disk active.".into()
            }
            "Клиент не в сети. Готов к пересозданию." if self == En => {
                "Client offline. Ready to recreate.".into()
            }
            "Начало процедуры пересоздания..." if self == En => {
                "Starting recreation...".into()
            }
            "Ожидание слияния родительского образа..." if self == En => {
                "Waiting for parent image merge...".into()
            }
            "Создание диска после слияния..." if self == En => {
                "Creating disk after merge...".into()
            }
            _ if self == En && text.starts_with("Пересоздан ") => {
                format!("Recreated {}", &text["Пересоздан ".len()..])
            }
            _ if self == En && text.starts_with("Восстановлен от родительского образа ") =>
            {
                format!(
                    "Restored from parent image {}",
                    &text["Восстановлен от родительского образа ".len()..]
                )
            }
            _ if self == En && text.starts_with("Ошибка: ") => {
                format!("Error: {}", &text["Ошибка: ".len()..])
            }
            _ => text.to_owned(),
        };
        translated
    }

    pub(crate) fn disk_size<'a>(self, text: &'a str) -> &'a str {
        match (self, text) {
            (En, "Файл не найден") => "File not found",
            (En, "Ошибка (PS)") => "PowerShell error",
            (En, "Ошибка") => "Error",
            _ => text,
        }
    }

    pub(crate) fn status_text(self, text: &str) -> String {
        if self == Ru {
            return text.to_owned();
        }
        let (prefix, message) = match text.find("] ") {
            Some(index) if text.starts_with('[') => (&text[..index + 2], &text[index + 2..]),
            _ => ("", text),
        };
        let translated = match message {
            "Система активна" => "System active".into(),
            "Пересоздание дисков завершено" => {
                "Disk recreation completed".into()
            }
            "Операция уже выполняется для выбранного диска или группы" => {
                "An operation is already running for the selected disk or group".into()
            }
            "Дождитесь завершения активных операций перед выходом" => {
                "Wait for active operations to finish before exiting".into()
            }
            _ if message.starts_with("Автообновление для ") => message
                .replacen("Автообновление для ", "Auto-update for ", 1)
                .replacen(" ВКЛ", " ON", 1)
                .replacen(" ВЫКЛ", " OFF", 1),
            _ if message.starts_with("Пересоздание диска ") => {
                message.replacen("Пересоздание диска ", "Recreating disk ", 1)
            }
            _ if message.starts_with("Начато слияние родительского образа группы '") => {
                message.replacen(
                    "Начато слияние родительского образа группы '",
                    "Starting parent image merge for group '",
                    1,
                )
            }
            _ if message.starts_with("Ошибка слияния: ") => {
                message.replacen("Ошибка слияния: ", "Merge error: ", 1)
            }
            _ => message
                .replace(
                    "Слияние VHDX-донора в родительский образ",
                    "Merging donor VHDX into parent image",
                )
                .replace("Создание диска для ", "Creating disk for ")
                .replace("Слияние группы '", "Merge of group '")
                .replace("' завершено", "' completed"),
        };
        format!("{prefix}{translated}")
    }
}

use Language::{En, Ru};
