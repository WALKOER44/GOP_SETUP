use std::collections::BTreeMap;

/// Key/value fields parsed from `/proc/cpuinfo` or `/proc/meminfo`-style text.
pub fn parse_colon_fields(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim();
            let value = value.trim();
            if !key.is_empty() && !value.is_empty() {
                map.entry(key.to_string())
                    .or_insert_with(|| value.to_string());
            }
        }
    }
    map
}

/// First `model name` from `/proc/cpuinfo`.
pub fn parse_cpu_model(cpuinfo: &str) -> Option<String> {
    parse_colon_fields(cpuinfo).get("model name").cloned()
}

/// Parses a base clock such as `@ 1.80GHz` from a CPU model string.
pub fn parse_base_clock_mhz(model: &str) -> Option<f64> {
    let at = model.rfind('@')?;
    let tail = model[at + 1..].trim();
    let lower = tail.to_lowercase();
    let number_end = lower.find("ghz").or_else(|| lower.find("mhz"))?;
    let number = lower[..number_end].trim().parse::<f64>().ok()?;
    if lower.contains("ghz") {
        Some(number * 1000.0)
    } else {
        Some(number)
    }
}

/// Cache size like `32K` or `8192 KB` to bytes.
pub fn parse_size_bytes(raw: &str) -> Option<u64> {
    let compact = raw.trim().to_uppercase().replace(' ', "");
    let split_at = compact
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(compact.len());
    let number = compact[..split_at].parse::<f64>().ok()?;
    let unit = compact[split_at..].trim();
    let multiplier: f64 = match unit {
        "B" | "" => 1.0,
        "K" | "KB" | "KIB" => 1024.0,
        "M" | "MB" | "MIB" => 1024.0 * 1024.0,
        "G" | "GB" | "GIB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((number * multiplier) as u64)
}

/// Parses the `PCI_ID` and `PCI_SUBSYS_ID` values from a sysfs `uevent` file.
pub fn parse_uevent(content: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in content.lines() {
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    map
}

/// Cleans a single-line `lspci` result into a device name.
///
/// Example input: `00:02.0 VGA compatible controller [0300]: Intel Corporation
/// CometLake-U GT2 [UHD Graphics] [8086:9b41] (rev 02)`
pub fn clean_lspci_name(line: &str) -> Option<String> {
    let (_, rest) = line.split_once(": ")?;
    let mut text = rest.trim();
    if text.ends_with(')') {
        if let Some(open) = text.rfind(" (rev ") {
            text = text[..open].trim();
        }
    }
    if let Some(bracket) = text.rfind(" [") {
        let candidate = &text[bracket + 2..];
        if let Some(id) = candidate.strip_suffix(']') {
            let is_pci_id = id.len() == 9
                && id.split_once(':').is_some_and(|(vendor, device)| {
                    vendor.len() == 4
                        && device.len() == 4
                        && vendor.chars().all(|c| c.is_ascii_hexdigit())
                        && device.chars().all(|c| c.is_ascii_hexdigit())
                });
            if is_pci_id {
                text = text[..bracket].trim();
            }
        }
    }
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// Parses `/proc/mounts` into (device, mount_point, filesystem).
pub fn parse_mounts(content: &str) -> Vec<(String, String, String)> {
    let mut result = Vec::new();
    for line in content.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 3 {
            continue;
        }
        result.push((
            fields[0].to_string(),
            unescape_mount(fields[1]),
            fields[2].to_string(),
        ));
    }
    result
}

fn unescape_mount(raw: &str) -> String {
    raw.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\134", "\\")
}

/// Parses the default gateway from `/proc/net/route`.
pub fn parse_default_gateway(route: &str) -> Option<String> {
    for line in route.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 {
            continue;
        }
        if fields[1] != "00000000" {
            continue;
        }
        let raw = u32::from_str_radix(fields[2], 16).ok()?;
        let octets = raw.to_le_bytes();
        return Some(format!(
            "{}.{}.{}.{}",
            octets[0], octets[1], octets[2], octets[3]
        ));
    }
    None
}

/// Nameservers from `/etc/resolv.conf`.
pub fn parse_dns_servers(content: &str) -> Vec<String> {
    let mut servers = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("nameserver") {
            if let Some(server) = rest.split_whitespace().next() {
                if !servers.iter().any(|existing| existing == server) {
                    servers.push(server.to_string());
                }
            }
        }
    }
    servers
}

/// Parse `/proc/asound/cards` into human-readable card names.
pub fn parse_asound_cards(content: &str) -> Vec<String> {
    let mut cards = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.contains('[') {
            continue;
        }
        if let Some((_, rest)) = trimmed.split_once("]: ") {
            let name = rest.trim();
            if !name.is_empty() {
                cards.push(name.to_string());
            }
        }
    }
    cards
}

/// Parses `/proc/net/wireless` for (interface, signal dBm).
pub fn parse_wireless_levels(content: &str) -> BTreeMap<String, i32> {
    let mut map = BTreeMap::new();
    for line in content.lines().skip(2) {
        if let Some((iface, rest)) = line.split_once(':') {
            let fields: Vec<&str> = rest.split_whitespace().collect();
            if let Some(level) = fields.get(2).and_then(|value| value.parse::<f64>().ok()) {
                map.insert(iface.trim().to_string(), level as i32);
            }
        }
    }
    map
}

/// Fills memory usage from `/proc/meminfo` values in kB.
pub fn memory_totals(meminfo: &BTreeMap<String, u64>) -> (u64, u64, u64, u64, u64) {
    let kb = |key: &str| meminfo.get(key).copied().unwrap_or(0).saturating_mul(1024);
    let total = kb("MemTotal");
    let available = kb("MemAvailable");
    let used = total.saturating_sub(available);
    let swap_total = kb("SwapTotal");
    let swap_free = kb("SwapFree");
    (total, used, available, swap_total, swap_free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpu_model_and_clock() {
        assert_eq!(
            parse_cpu_model(
                "processor\t: 0\nmodel name\t: Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz\n"
            ),
            Some("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz".to_string())
        );
        let mhz = parse_base_clock_mhz("Intel(R) Core(TM) i7-10510U CPU @ 1.80GHz").unwrap();
        assert!((mhz - 1800.0).abs() < 0.01);
        assert_eq!(parse_base_clock_mhz("ARM @ 2400MHz"), Some(2400.0));
        assert_eq!(parse_base_clock_mhz("unknown model"), None);
    }

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_size_bytes("32K"), Some(32 * 1024));
        assert_eq!(parse_size_bytes("8192 KB"), Some(8192 * 1024));
        assert_eq!(parse_size_bytes("2M"), Some(2 * 1024 * 1024));
        assert_eq!(parse_size_bytes("bogus"), None);
    }

    #[test]
    fn cleans_lspci_output() {
        let line = "00:02.0 VGA compatible controller [0300]: Intel Corporation CometLake-U GT2 [UHD Graphics] [8086:9b41] (rev 02)";
        assert_eq!(
            clean_lspci_name(line).as_deref(),
            Some("Intel Corporation CometLake-U GT2 [UHD Graphics]")
        );
        assert_eq!(clean_lspci_name("garbage"), None);
    }

    #[test]
    fn parses_uevent() {
        let map = parse_uevent("DRIVER=i915\nPCI_CLASS=30000\nPCI_ID=8086:9B41\n");
        assert_eq!(map.get("DRIVER").map(String::as_str), Some("i915"));
        assert_eq!(map.get("PCI_ID").map(String::as_str), Some("8086:9B41"));
    }

    #[test]
    fn parses_mounts_and_gateway_and_dns() {
        let mounts = parse_mounts("/dev/nvme0n1p2 / ext4 rw 0 0\ntmpfs /tmp tmpfs rw 0 0\n/dev/sda1 /media/My\\040Disk vfat rw 0 0\n");
        assert_eq!(mounts.len(), 3);
        assert_eq!(mounts[2].1, "/media/My Disk");

        let route = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\nwlan0\t00000000\t0101A8C0\t0003\t0\t0\t0\t00000000\t0\t0\t0\n";
        assert_eq!(parse_default_gateway(route).as_deref(), Some("192.168.1.1"));
        assert_eq!(parse_default_gateway("garbage"), None);

        let dns = parse_dns_servers(
            "nameserver 192.168.1.1\n# comment\nnameserver 1.1.1.1\nnameserver 192.168.1.1\n",
        );
        assert_eq!(dns, vec!["192.168.1.1", "1.1.1.1"]);
    }

    #[test]
    fn parses_wireless_and_asound() {
        let levels = parse_wireless_levels(
            "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE\n face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22\n wlan0: 0000   70.  -40.  -256        0      0      0      0      0        0\n",
        );
        assert_eq!(levels.get("wlan0"), Some(&-40));

        let cards = parse_asound_cards(" 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n                      HDA Intel PCH at 0x irq 1\n");
        assert_eq!(cards, vec!["HDA-Intel - HDA Intel PCH"]);
    }

    #[test]
    fn computes_memory_totals() {
        let mut meminfo = BTreeMap::new();
        meminfo.insert("MemTotal".to_string(), 16_000_000);
        meminfo.insert("MemAvailable".to_string(), 8_000_000);
        meminfo.insert("SwapTotal".to_string(), 2_000_000);
        meminfo.insert("SwapFree".to_string(), 1_500_000);
        let (total, used, available, swap_total, swap_free) = memory_totals(&meminfo);
        assert_eq!(total, 16_000_000 * 1024);
        assert_eq!(used, 8_000_000 * 1024);
        assert_eq!(available, 8_000_000 * 1024);
        assert_eq!(swap_total, 2_000_000 * 1024);
        assert_eq!(swap_free, 1_500_000 * 1024);
    }
}
