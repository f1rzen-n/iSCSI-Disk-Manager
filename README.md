<img src="assets/app_icon.png" width="128" alt="iSCSI-Disk-Manager-WS icon">

# iSCSI-Disk-Manager-WS

Нативное приложение для Windows Server для управления физическими iSCSI-клиентами с загрузкой из разностных VHDX-дисков. Версия **1.0.1** на Rust + eframe/egui.

[Скачать Windows EXE](../../releases/latest) · [Автор: f1rzen-n](https://github.com/f1rzen-n/)

## Возможности

- Мониторинг доступности клиентов и состояния дисков в реальном времени.
- Автоматическое и ручное пересоздание разностных VHDX.
- Массовое пересоздание готовых дисков.
- Слияние разностного диска с родительским образом через `Merge-VHD`.
- Редактор групп, iSCSI-целей и клиентов.
- Русский и английский интерфейс с сохранением выбора.
- Встроенная вкладка лога, иконка приложения, скрытая внешняя консоль.
- Блокировка конфликтующих операций и проверка ошибок перед удалением VHDX.

## Требования

- Windows Server с компонентами Hyper-V и iSCSI Target Server.
- PowerShell с модулями `Hyper-V` и `IscsiTarget`.
- Запуск от имени администратора.
- Предварительно настроенные iSCSI Target и iSCSI Initiator.

## Запуск

Скачайте `iSCSI-Disk-Manager-WS.exe` из [Releases](../../releases/latest) и запустите от имени администратора.

При первом запуске рядом с EXE создаётся `config.json`. Также можно скопировать `config.example.json` в `config.json` и указать свои значения:

- `parent_image_path` — родительский VHDX-образ группы;
- `client_ip` — IP-адрес клиента;
- `target_name` — имя iSCSI-цели;
- `vhdx_path` — путь к разностному VHDX клиента;
- `language` — `ru` или `en`.

Проверка конфигурации без запуска GUI:

```powershell
.\iSCSI-Disk-Manager-WS.exe --check-config config.json
```

## Сборка

Требуется стабильный Rust и Windows-инструменты для GNU `windres` либо MSVC.

```powershell
cargo build --release
```

Готовый файл: `target/release/iSCSI-Disk-Manager-WS.exe`.

## English

iSCSI-Disk-Manager-WS is a native Windows Server application for managing physical iSCSI clients booting from differencing VHDX disks.

Features include live monitoring, automatic and manual disk recreation, mass operations, `Merge-VHD`, a group and client editor, Russian/English UI, an integrated log tab, and an embedded application icon.

Download the executable from [Releases](../../releases/latest), run it as administrator, and edit the generated `config.json` or use `config.example.json` as a starting point.

Build with `cargo build --release` using stable Rust and Windows resource tools.

## Лицензия

[MIT License](LICENSE)
