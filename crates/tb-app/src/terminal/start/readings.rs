//! Readings of the processor, the graphics card, the network and the disk, from counters of this
//! computer. Linux only: what is asked of macOS and Windows for the other values has none of them.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use tb_core::template::Field;

use super::system::{self, file};

/// A reading older than this says nothing about how fast a counter runs now.
const STALE: Duration = Duration::from_secs(6);

/// Keeps what the last reading counted, for the values that are a speed.
#[derive(Default)]
pub(super) struct Sampler {
    cpu: Option<Counted>,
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
        for &field in fields {
            let value = match field {
                Field::CpuUse => self.cpu_use(),
                _ => system::value(field, Path::new("")),
            };
            values.extend(value.map(|value| (field, value)));
        }
        values
    }

    fn cpu_use(&mut self) -> Option<String> {
        let times = cpu_times(&file("/proc/stat")?)?;
        let ([busy, all], _) = grown(&mut self.cpu, times)?;
        Some(percent((busy * 100 + all / 2) / all.max(1)))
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
