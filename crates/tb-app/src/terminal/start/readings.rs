//! Readings of the processor, the graphics card, the network and the disk, from counters of this
//! computer. Linux only: what is asked of macOS and Windows for the other values has none of them.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tb_core::template::Field;

use super::system::{self, file, output};

/// A reading older than this says nothing about how fast a counter runs now.
const STALE: Duration = Duration::from_secs(6);

/// Keeps what the last reading counted, for the values that are a speed.
#[derive(Default)]
pub(super) struct Sampler {
    cpu: Option<Counted>,
    net: Option<Counted>,
}

/// Two counters that only grow, and when they were read.
#[derive(Clone, Copy)]
struct Counted {
    at: Instant,
    both: [u64; 2],
}

/// What the counters have grown by since `last`, and in how long. `None` without a recent reading.
fn grown(last: &mut Option<Counted>, both: [u64; 2]) -> Option<([u64; 2], Duration)> {
    let at = Instant::now();
    let last = last.replace(Counted { at, both })?;
    let took = at.duration_since(last.at);
    let by = [0, 1].map(|i| both[i].saturating_sub(last.both[i]));
    (took <= STALE).then_some((by, took))
}

impl Sampler {
    /// What the fields say now. One that the system does not give is not in the answer, nor is a
    /// speed at its first reading.
    pub(super) fn read(&mut self, fields: &[Field]) -> HashMap<Field, String> {
        let mut values = HashMap::new();
        // Asked once for both of its numbers.
        let mut answer = None;
        let mut smi = || *answer.get_or_insert_with(nvidia_smi);
        for &field in fields {
            let value = match field {
                Field::CpuUse => self.cpu_use(),
                Field::GpuUse => gpu_busy().or_else(|| Some(percent(smi()?[0]))),
                // Both at once, below: they are read from one count.
                Field::NetDown | Field::NetUp => continue,
                Field::GpuTemp => gpu_temperature().or_else(|| Some(celsius(smi()?[1] as i64))),
                _ => system::value(field, Path::new("")),
            };
            values.extend(value.map(|value| (field, value)));
        }
        let speed = |f: &Field| matches!(f, Field::NetDown | Field::NetUp);
        if fields.iter().any(speed)
            && let Some([down, up]) = self.net_speed()
        {
            values.extend([(Field::NetDown, down), (Field::NetUp, up)]);
        }
        values
    }

    fn cpu_use(&mut self) -> Option<String> {
        let times = cpu_times(&file("/proc/stat")?)?;
        let ([busy, all], _) = grown(&mut self.cpu, times)?;
        Some(percent((busy * 100 + all / 2) / all.max(1)))
    }

    fn net_speed(&mut self) -> Option<[String; 2]> {
        let (by, took) = grown(&mut self.net, net_bytes()?)?;
        let millis = u64::try_from(took.as_millis()).unwrap_or(u64::MAX).max(1);
        Some(by.map(|bytes| format!("{:12}", format!("{}/s", size(bytes * 1000 / millis)))))
    }
}

/// What a field says when the start screen is laid out. A speed is not known yet: it has its place,
/// and the first refresh fills it.
pub(super) fn value(field: Field) -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    match field {
        Field::CpuUse => cpu_times(&file("/proc/stat")?).map(|_| waiting(4)),
        Field::CpuTemp => cpu_temperature(),
        Field::DiskName => disk_name(),
        Field::NetDown | Field::NetUp => net_bytes().map(|_| waiting(12)),
        Field::NetReceived => Some(total(net_bytes()?[0])),
        Field::NetSent => Some(total(net_bytes()?[1])),
        Field::GpuUse => gpu_busy().or_else(|| nvidia().then(|| waiting(4))),
        Field::GpuTemp => gpu_temperature().or_else(|| nvidia().then(|| waiting(6))),
        _ => None,
    }
}

// Readings are padded to the most they take, so that a new one stays in its place.

fn waiting(width: usize) -> String {
    format!("{:width$}", "…")
}

fn percent(value: u64) -> String {
    format!("{:4}", format!("{value}%"))
}

fn degrees(path: &Path) -> Option<String> {
    let millis: i64 = fs::read_to_string(path).ok()?.trim().parse().ok()?;
    Some(celsius(millis / 1000))
}

fn celsius(degrees: i64) -> String {
    format!("{:6}", format!("{degrees} °C"))
}

/// Of the first card with a sensor. A graphics processor inside the processor has none.
fn gpu_temperature() -> Option<String> {
    cards().find_map(|card| {
        let sensors = entries(card.join("hwmon"));
        sensors.iter().find_map(|s| degrees(&s.join("temp1_input")))
    })
}

/// The folders in `path`, in the order of their names.
fn entries(path: impl AsRef<Path>) -> Vec<PathBuf> {
    let found = fs::read_dir(path).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = found.map(|entry| entry.path()).collect();
    found.sort();
    found
}

/// Of the sensor of the processor itself. The others, such as that of the board, are left.
fn cpu_temperature() -> Option<String> {
    entries("/sys/class/hwmon").iter().find_map(|sensor| {
        let name = fs::read_to_string(sensor.join("name")).ok()?;
        let labelled = |label: &str| {
            let of_label = |path: &PathBuf| {
                let file = path.file_name()?.to_str()?.strip_suffix("_label")?;
                let said = fs::read_to_string(path).ok()?;
                (said.trim() == label).then(|| sensor.join(format!("{file}_input")))
            };
            entries(sensor).iter().find_map(of_label)
        };
        let input = match name.trim() {
            "coretemp" => labelled("Package id 0")?,
            "k10temp" | "zenpower" => labelled("Tdie")
                .or_else(|| labelled("Tctl"))
                .unwrap_or_else(|| sensor.join("temp1_input")),
            "cpu_thermal" => sensor.join("temp1_input"),
            _ => return None,
        };
        degrees(&input)
    })
}

/// The cards, in the order of their numbers, without their outputs.
fn cards() -> impl Iterator<Item = PathBuf> {
    let card = |path: &PathBuf| {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        name.starts_with("card") && !name.contains('-')
    };
    let cards = entries("/sys/class/drm").into_iter().filter(card);
    cards.map(|path| path.join("device"))
}

/// What `amdgpu` says. Intel cards give no such number to a program without rights.
fn gpu_busy() -> Option<String> {
    cards().find_map(|card| {
        let busy = fs::read_to_string(card.join("gpu_busy_percent")).ok()?;
        busy.trim().parse().ok().map(percent)
    })
}

/// Whether the driver of NVIDIA is loaded, which says nothing in `/sys`: its program does.
fn nvidia() -> bool {
    Path::new("/proc/driver/nvidia/gpus").exists()
}

/// Use and temperature of the first NVIDIA card. A card that sleeps is not woken for it.
fn nvidia_smi() -> Option<[u64; 2]> {
    let asleep = |card: &PathBuf| {
        let address = card.file_name().unwrap_or_default();
        let status = Path::new("/sys/bus/pci/devices")
            .join(address)
            .join("power/runtime_status");
        fs::read_to_string(status).is_ok_and(|s| s.trim() == "suspended")
    };
    let cards = entries("/proc/driver/nvidia/gpus");
    if cards.iter().all(asleep) {
        return None;
    }
    let query = "--query-gpu=utilization.gpu,temperature.gpu";
    let says = output("nvidia-smi", &[query, "--format=csv,noheader,nounits"])?;
    nvidia_numbers(&says)
}

/// `12, 45`, a line for each card.
fn nvidia_numbers(says: &str) -> Option<[u64; 2]> {
    let (used, degrees) = says.lines().next()?.split_once(',')?;
    Some([used.trim().parse().ok()?, degrees.trim().parse().ok()?])
}

/// `3.4 MiB`.
fn size(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut units = ["B", "KiB", "MiB", "GiB", "TiB"].into_iter();
    let mut unit = units.next().unwrap_or_default();
    while size >= 1024.0
        && let Some(larger) = units.next()
    {
        (size, unit) = (size / 1024.0, larger);
    }
    let decimals = usize::from(unit != "B");
    format!("{size:.decimals$} {unit}")
}

fn total(bytes: u64) -> String {
    format!("{:10}", size(bytes))
}

/// Bytes received and sent since the system started.
fn net_bytes() -> Option<[u64; 2]> {
    let card = |name: &str| {
        Path::new("/sys/class/net")
            .join(name)
            .join("device")
            .exists()
    };
    card_bytes(&file("/proc/net/dev")?, card)
}

/// The sum over the network cards in `/proc/net/dev`. Bridges and tunnels are left out: their bytes
/// pass through a card too.
fn card_bytes(table: &str, is_card: impl Fn(&str) -> bool) -> Option<[u64; 2]> {
    let mut sum = None;
    for (name, numbers) in table.lines().filter_map(|l| l.split_once(':')) {
        if !is_card(name.trim()) {
            continue;
        }
        let mut numbers = numbers.split_whitespace();
        let received: u64 = numbers.next()?.parse().ok()?;
        let sent: u64 = numbers.nth(7)?.parse().ok()?;
        let [down, up] = sum.unwrap_or([0; 2]);
        sum = Some([down + received, up + sent]);
    }
    sum
}

/// The model of the disk that holds `/`.
fn disk_name() -> Option<String> {
    let mounts = file("/proc/self/mounts")?;
    let device = mounts.lines().rev().find_map(|line| {
        let mut parts = line.split(' ');
        let source = parts.next()?;
        (parts.next()? == "/" && source.starts_with("/dev/")).then_some(source)
    })?;
    let device = fs::canonicalize(device).ok()?;
    let block = Path::new("/sys/class/block").join(device.file_name()?);
    let mut block = fs::canonicalize(block).ok()?;
    // Encrypted and joined volumes stand on other devices. Bounded, though none names itself.
    for _ in 0..8 {
        let Some(under) = entries(block.join("slaves")).into_iter().next() else {
            break;
        };
        block = fs::canonicalize(under).ok()?;
    }
    if block.join("partition").exists() {
        block.pop();
    }
    // A memory card has a name where other disks have a model.
    let read = |what: &str| fs::read_to_string(block.join("device").join(what)).ok();
    let name = read("model").or_else(|| read("name"))?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// The time the processors were busy and all their time, from the first line of `/proc/stat`.
fn cpu_times(stat: &str) -> Option<[u64; 2]> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    // user nice system idle iowait irq softirq steal; guest time is in user already.
    let times = line.split_whitespace().take(8).map(str::parse::<u64>);
    let times: Vec<u64> = times.collect::<Result<_, _>>().ok()?;
    let all: u64 = times.iter().sum();
    let idle = times.get(3)? + times.get(4)?;
    Some([all - idle, all])
}

#[cfg(test)]
#[path = "readings_tests.rs"]
mod tests;
