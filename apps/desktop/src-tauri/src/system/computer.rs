//! What kind of computer this is: memory, free disk, processor, graphics,
//! model and system version.
//!
//! Read for `commands::telemetry::send_computer_specs`, and the system version
//! alone for `commands::error_report`. Every
//! value describes a kind of computer, never this one: the computer's name,
//! the user's name, serial numbers, hardware and disk ids and network
//! addresses are not read here and must never be. A value that can't be read
//! is left out.

use std::path::Path;

use serde::Serialize;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// What the endpoint accepts; see `apps/telemetry/src/computer.ts`.
const MAX_NAME: usize = 64;
/// More than a laptop's built-in and separate graphics is not worth knowing.
const MAX_GRAPHICS: usize = 2;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerSpecs {
    /// "Windows 11 24H2".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    /// "Dell Inspiron 15 3511".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processor: Option<String>,
    /// Physical cores.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cores: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ram_gb: Option<u64>,
    /// A range, never the figure. See [`free_disk_range`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_disk: Option<&'static str>,
}

/// "Ubuntu 24.04". Also sent with an error; see `commands::error_report`.
pub fn system() -> Option<String> {
    platform::system().as_deref().and_then(clean)
}

/// Reads the specs. `data_dir` picks the disk: the one Sajilo keeps its data
/// on, where a download would go. Blocks, so call it off the async runtime.
pub fn read(data_dir: &Path) -> ComputerSpecs {
    let hardware = System::new_with_specifics(
        RefreshKind::nothing()
            .with_memory(MemoryRefreshKind::nothing().with_ram())
            .with_cpu(CpuRefreshKind::nothing()),
    )
    .ok();
    ComputerSpecs {
        system: system(),
        model: platform::model().as_deref().and_then(clean),
        processor: hardware
            .as_ref()
            .and_then(|hardware| clean(hardware.cpus().first()?.brand())),
        cores: System::physical_core_count()
            .ok()
            .filter(|cores| *cores > 0),
        graphics: join_graphics(&platform::graphics()),
        ram_gb: hardware.and_then(|hardware| whole_gb(hardware.total_memory())),
        free_disk: fs4::available_space(data_dir).ok().map(free_disk_range),
    }
}

/// Memory in whole GB. Systems report a little less than is fitted, having
/// kept some for themselves, so 15.7 is a 16 GB computer.
const fn whole_gb(bytes: u64) -> Option<u64> {
    const GB: u64 = 1 << 30;
    match (bytes + GB / 2) / GB {
        0 => None,
        gb => Some(gb),
    }
}

const fn free_disk_range(bytes: u64) -> &'static str {
    const GB: u64 = 1_000_000_000;
    match bytes / GB {
        0..5 => "under-5",
        5..20 => "5-20",
        20..50 => "20-50",
        _ => "over-50",
    }
}

/// A name as the endpoint accepts it: plain characters, single spaces, not too
/// long. `None` for what a maker left unfilled.
fn clean(name: &str) -> Option<String> {
    const PLACEHOLDERS: &[&str] = &[
        "to be filled by o.e.m",
        "system product name",
        "system manufacturer",
        "default string",
        "not applicable",
        "not specified",
        "unknown",
        "none",
    ];
    let plain: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " ()@.,+/_#&-".contains(*c))
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let plain = plain.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    let lower = plain.to_ascii_lowercase();
    if plain.is_empty() || PLACEHOLDERS.iter().any(|filler| lower.contains(filler)) {
        return None;
    }
    // ASCII only by now, so any byte is a character boundary.
    Some(plain[..plain.len().min(MAX_NAME)].trim_end().to_owned())
}

/// The maker and model as people say them: "Dell Inspiron 15 3511" from
/// "Dell Inc." and "Inspiron 15 3511", without repeating a maker the model
/// already starts with. A model nobody filled in leaves nothing.
#[cfg(any(target_os = "windows", target_os = "linux", test))]
fn maker_and_model(maker: Option<&str>, model: Option<&str>) -> Option<String> {
    const COMPANY_WORDS: &[&str] = &["inc", "corporation", "corp", "co", "ltd", "computer"];
    let model = clean(model?)?;
    let maker = maker.and_then(clean).unwrap_or_default();
    let maker = maker
        .split([' ', ','])
        .filter(|word| {
            let word = word.trim_end_matches('.').to_ascii_lowercase();
            !word.is_empty() && !COMPANY_WORDS.contains(&word.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ");
    if maker.is_empty()
        || model
            .to_ascii_lowercase()
            .starts_with(&maker.to_ascii_lowercase())
    {
        return Some(model);
    }
    Some(format!("{maker} {model}"))
}

/// Lenovo puts a part number where others put the model, and the name people
/// know ("ThinkPad T14 Gen 3") in the version.
#[cfg(any(target_os = "windows", target_os = "linux", test))]
fn model_field<'a>(
    maker: Option<&str>,
    product: Option<&'a str>,
    version: Option<&'a str>,
) -> Option<&'a str> {
    let lenovo = maker.is_some_and(|maker| maker.to_ascii_lowercase().contains("lenovo"));
    if lenovo {
        version
            .filter(|version| clean(version).is_some_and(|name| name.len() > 3))
            .or(product)
    } else {
        product
    }
}

fn join_graphics(names: &[String]) -> Option<String> {
    let mut names: Vec<String> = names.iter().filter_map(|name| clean(name)).collect();
    // Sorted, so the same pair always reads the same.
    names.sort_unstable();
    names.dedup();
    names.truncate(MAX_GRAPHICS);
    (!names.is_empty()).then(|| names.join(" + "))
}

#[cfg(target_os = "macos")]
mod platform {
    use sysinfo::{Gpus, Product, System};

    pub fn system() -> Option<String> {
        Some(format!("macOS {}", System::os_version().ok()?))
    }

    /// Apple's own identifier for the model, such as `MacBookPro18,3`.
    pub fn model() -> Option<String> {
        Product::name().ok()
    }

    pub fn graphics() -> Vec<String> {
        let Ok(gpus) = Gpus::new_with_refreshed_list() else {
            return Vec::new();
        };
        gpus.iter()
            .filter_map(|gpu| gpu.model().map(str::to_owned))
            .collect()
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    /// Display adapters, one numbered subkey each.
    const DISPLAY_CLASS: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

    fn key(path: &str) -> Option<RegKey> {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path).ok()
    }

    fn text(key: &RegKey, name: &str) -> Option<String> {
        key.get_value::<String, _>(name).ok()
    }

    /// The registry still calls Windows 11 "Windows 10", so the number comes
    /// from the build. Windows 10 before 20H2 has only the older `ReleaseId`.
    pub fn system() -> Option<String> {
        let current = key(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")?;
        let number = if crate::system::windows_version::is_windows_11() {
            11
        } else {
            10
        };
        let release = text(&current, "DisplayVersion")
            .or_else(|| text(&current, "ReleaseId"))
            .unwrap_or_default();
        Some(format!("Windows {number} {release}"))
    }

    pub fn model() -> Option<String> {
        let bios = key(r"HARDWARE\DESCRIPTION\System\BIOS")?;
        let maker = text(&bios, "SystemManufacturer");
        let product = text(&bios, "SystemProductName");
        let version = text(&bios, "SystemVersion");
        let model = super::model_field(maker.as_deref(), product.as_deref(), version.as_deref());
        super::maker_and_model(maker.as_deref(), model)
    }

    /// Only adapters on the PCI bus, which leaves out remote-desktop and
    /// virtual screens. A card since removed can still be listed.
    pub fn graphics() -> Vec<String> {
        let Some(class) = key(DISPLAY_CLASS) else {
            return Vec::new();
        };
        class
            .enum_keys()
            .flatten()
            .filter_map(|name| {
                let adapter = class.open_subkey(name).ok()?;
                let device = text(&adapter, "MatchingDeviceId")?.to_ascii_lowercase();
                device
                    .starts_with("pci")
                    .then(|| text(&adapter, "DriverDesc"))
                    .flatten()
            })
            .collect()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs;
    use std::path::Path;

    use sysinfo::System;

    pub fn system() -> Option<String> {
        let name = System::name().ok()?;
        // Rolling distributions have no version.
        Some(format!(
            "{name} {}",
            System::os_version().unwrap_or_default()
        ))
    }

    pub fn model() -> Option<String> {
        let field = |name: &str| fs::read_to_string(format!("/sys/class/dmi/id/{name}")).ok();
        let maker = field("sys_vendor");
        let product = field("product_name");
        let version = field("product_version");
        let model = super::model_field(maker.as_deref(), product.as_deref(), version.as_deref());
        super::maker_and_model(maker.as_deref(), model).or_else(|| {
            // ARM boards describe themselves here instead.
            fs::read_to_string("/sys/firmware/devicetree/base/model").ok()
        })
    }

    /// The card's PCI numbers, looked up in the names file most distributions
    /// ship. Asking Vulkan or a driver would load it into the app.
    pub fn graphics() -> Vec<String> {
        let Some(names) = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids"]
            .iter()
            .find_map(|path| fs::read(path).ok())
        else {
            return Vec::new();
        };
        let names = String::from_utf8_lossy(&names);
        let Ok(cards) = fs::read_dir("/sys/class/drm") else {
            return Vec::new();
        };
        cards
            .flatten()
            // `card0`, not its outputs (`card0-HDMI-A-1`).
            .filter(|card| {
                let name = card.file_name();
                let name = name.to_string_lossy();
                name.starts_with("card") && !name.contains('-')
            })
            .filter_map(|card| {
                let device = card.path().join("device");
                super::pci_name(
                    &names,
                    &pci_id(&device, "vendor")?,
                    &pci_id(&device, "device")?,
                )
            })
            .collect()
    }

    /// `0x8086` as the names file writes it, `8086`.
    fn pci_id(device: &Path, field: &str) -> Option<String> {
        let id = fs::read_to_string(device.join(field)).ok()?;
        Some(id.trim().trim_start_matches("0x").to_ascii_lowercase())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform {
    pub const fn system() -> Option<String> {
        None
    }
    pub const fn model() -> Option<String> {
        None
    }
    pub const fn graphics() -> Vec<String> {
        Vec::new()
    }
}

/// A device's name in a `pci.ids` file: makers start a line, their devices
/// follow indented by one tab, and subsystems by two.
#[cfg(any(target_os = "linux", test))]
fn pci_name(names: &str, vendor: &str, device: &str) -> Option<String> {
    let mut lines = names.lines();
    let maker = lines.find_map(|line| line.strip_prefix(vendor)?.strip_prefix("  "))?;
    let model = lines
        .take_while(|line| line.starts_with('\t') || line.starts_with('#') || line.is_empty())
        .find_map(|line| {
            line.strip_prefix('\t')?
                .strip_prefix(device)?
                .strip_prefix("  ")
        })?;
    // "TU117M [GeForce GTX 1650 Mobile]": the part in brackets is the name
    // people know.
    let model = model
        .split_once('[')
        .and_then(|(_, name)| name.split_once(']'))
        .map_or(model, |(name, _)| name);
    let maker = maker.split_whitespace().next()?;
    Some(format!("{maker} {model}"))
}

#[cfg(test)]
mod tests {
    use super::{
        ComputerSpecs, clean, free_disk_range, join_graphics, maker_and_model, model_field,
        pci_name, read, whole_gb,
    };

    #[test]
    fn memory_is_whole_gb() {
        assert_eq!(whole_gb(0), None);
        assert_eq!(whole_gb(16 << 30), Some(16));
        assert_eq!(whole_gb(16_890_000_000), Some(16), "15.7 GB usable of 16");
        assert_eq!(whole_gb(8_250_000_000), Some(8));
    }

    #[test]
    fn free_disk_is_only_ever_a_range() {
        const GB: u64 = 1_000_000_000;
        assert_eq!(free_disk_range(0), "under-5");
        assert_eq!(free_disk_range(5 * GB - 1), "under-5");
        assert_eq!(free_disk_range(5 * GB), "5-20");
        assert_eq!(free_disk_range(20 * GB), "20-50");
        assert_eq!(free_disk_range(50 * GB), "over-50");
    }

    #[test]
    fn names_are_plain_and_short() {
        assert_eq!(
            clean("  Intel(R)  Core(TM) i5-1135G7 @ 2.40GHz\0").as_deref(),
            Some("Intel(R) Core(TM) i5-1135G7 @ 2.40GHz")
        );
        assert_eq!(clean("Radeon™ 780M").as_deref(), Some("Radeon 780M"));
        assert_eq!(clean("To Be Filled By O.E.M."), None);
        assert_eq!(clean("Default string"), None);
        assert_eq!(clean(" \n"), None);
        assert_eq!(clean(&"x".repeat(200)).map(|name| name.len()), Some(64));
    }

    #[test]
    fn a_model_reads_as_people_say_it() {
        let name = |maker, model| maker_and_model(Some(maker), Some(model));
        assert_eq!(
            name("Dell Inc.", "Inspiron 15 3511").as_deref(),
            Some("Dell Inspiron 15 3511")
        );
        assert_eq!(
            name("HP", "HP Pavilion Laptop 15").as_deref(),
            Some("HP Pavilion Laptop 15")
        );
        assert_eq!(
            name("ASUSTeK COMPUTER INC.", "VivoBook X515").as_deref(),
            Some("ASUSTeK VivoBook X515")
        );
        assert_eq!(name("Gigabyte", "To be filled by O.E.M."), None);
        assert_eq!(maker_and_model(Some("Dell Inc."), None), None);
        assert_eq!(
            model_field(Some("LENOVO"), Some("21AH"), Some("ThinkPad T14 Gen 3")),
            Some("ThinkPad T14 Gen 3")
        );
        assert_eq!(
            model_field(Some("Dell Inc."), Some("Inspiron"), Some("1.0")),
            Some("Inspiron")
        );
    }

    #[test]
    fn graphics_are_named_from_pci_ids() {
        let names = "# comment\n\
            10de  NVIDIA Corporation\n\
            \t1f99  TU117M [GeForce GTX 1650 Mobile / Max-Q]\n\
            \t\t1043 109f  Subsystem\n\
            8086  Intel Corporation\n\
            \t1f99  Not this one\n\
            \t9a49  TigerLake-LP GT2 [Iris Xe Graphics]\n";
        assert_eq!(
            pci_name(names, "8086", "9a49").as_deref(),
            Some("Intel Iris Xe Graphics")
        );
        assert_eq!(
            pci_name(names, "10de", "1f99").as_deref(),
            Some("NVIDIA GeForce GTX 1650 Mobile / Max-Q")
        );
        assert_eq!(pci_name(names, "10de", "9a49"), None, "another maker's");
        assert_eq!(pci_name(names, "ffff", "9a49"), None);
    }

    #[test]
    fn graphics_are_listed_once_in_a_fixed_order() {
        let names = ["NVIDIA X", "Intel Y", "NVIDIA X"].map(str::to_owned);
        assert_eq!(join_graphics(&names).as_deref(), Some("Intel Y + NVIDIA X"));
        assert_eq!(join_graphics(&[]), None);
    }

    #[test]
    fn what_cannot_be_read_is_left_out() {
        let json = serde_json::to_value(ComputerSpecs::default()).unwrap();
        assert_eq!(json, serde_json::json!({}));
    }

    #[test]
    fn this_computer_can_be_read() {
        let specs = read(&std::env::temp_dir());
        assert!(specs.ram_gb.is_some());
        assert!(specs.free_disk.is_some());
        assert!(specs.system.is_some());
    }
}
