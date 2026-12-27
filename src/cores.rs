//! How busy each core of the machine is, for the dashboard. The kernel only
//! says how much processor a container uses in all, not on which core, so
//! this is for the whole machine: every map shares these cores.

use crate::{app::App, db::now, live::Event};
use serde::Serialize;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(5);
/// Five minutes of samples.
pub const KEEP: usize = 60;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sample {
    pub at: i64,
    /// Percent of each core the panel may use, in the order of the machine.
    pub cores: Vec<f32>,
}

/// Cores this process may run on, from "Cpus_allowed_list: 0-3,8".
fn allowed(status: &str) -> Option<Vec<usize>> {
    let list = status.lines().find_map(|line| line.strip_prefix("Cpus_allowed_list:"))?.trim();
    let mut cores = Vec::new();
    for part in list.split(',').filter(|part| !part.is_empty()) {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        cores.extend(from.trim().parse::<usize>().ok()?..=to.trim().parse::<usize>().ok()?);
    }
    Some(cores)
}

/// Busy and total time of each core, as counted since the machine started.
/// Inside a container the file lists every core of the host: only the ones
/// this process may use count. In an LXC container `lxcfs` already lists
/// only those, sometimes numbered from 0.
fn times(stat: &str, allowed: Option<&[usize]>) -> Vec<(u64, u64)> {
    let all: Vec<(usize, (u64, u64))> = stat
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let index = fields.next()?.strip_prefix("cpu")?.parse().ok()?;
            // user nice system idle iowait irq softirq steal
            let numbers: Vec<u64> = fields.take(8).map(|field| field.parse().unwrap_or(0)).collect();
            let total: u64 = numbers.iter().sum();
            let idle = numbers.get(3).copied().unwrap_or(0) + numbers.get(4).copied().unwrap_or(0);
            Some((index, (total - idle, total)))
        })
        .collect();
    let mine: Vec<_> =
        all.iter().filter(|(index, _)| allowed.is_none_or(|list| list.contains(index))).map(|(_, t)| *t).collect();
    if mine.is_empty() { all.into_iter().map(|(_, times)| times).collect() } else { mine }
}

/// Percent of each core between two readings.
fn percents(before: &[(u64, u64)], after: &[(u64, u64)]) -> Option<Vec<f32>> {
    (before.len() == after.len() && !after.is_empty()).then(|| {
        before
            .iter()
            .zip(after)
            .map(|((busy_before, total_before), (busy, total))| {
                let total = total.saturating_sub(*total_before);
                let busy = busy.saturating_sub(*busy_before);
                let share = if total == 0 { 0.0 } else { 100.0 * busy as f64 / total as f64 };
                ((share.clamp(0.0, 100.0) * 10.0).round() / 10.0) as f32
            })
            .collect()
    })
}

fn read() -> Option<Vec<(u64, u64)>> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    Some(times(&stat, allowed(&status).as_deref()))
}

pub async fn run(app: App) {
    let mut before = read();
    loop {
        tokio::time::sleep(EVERY).await;
        let after = read();
        if let (Some(before), Some(after)) = (&before, &after)
            && let Some(cores) = percents(before, after)
        {
            let sample = Sample { at: now(), cores };
            app.live.push_cores(sample.clone());
            app.live.send(Event::Cores(sample));
        }
        before = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cores_of_the_panel_count() {
        assert_eq!(allowed("Name:\tarkel\nCpus_allowed_list:\t0-2,5\n"), Some(vec![0, 1, 2, 5]));
        assert_eq!(allowed("Cpus_allowed_list:\t3\n"), Some(vec![3]));
        assert_eq!(allowed("Name:\tarkel\n"), None);
        let stat = "cpu  10 0 10 80 0 0 0 0 0 0\ncpu0 5 0 5 40 0 0 0 0 0 0\n\
                    cpu1 1 0 1 7 1 0 0 0 0 0\ncpu5 2 1 1 6 0 0 0 0\nintr 1 2 3\n";
        assert_eq!(times(stat, None), [(10, 50), (2, 10), (4, 10)]);
        assert_eq!(times(stat, Some(&[1, 5])), [(2, 10), (4, 10)]);
        // lxcfs numbers them from 0 while the process sees the host's numbers.
        assert_eq!(times(stat, Some(&[8, 9])).len(), 3);
    }

    #[test]
    fn busy_time_becomes_a_percent() {
        let before = [(10, 100), (50, 100)];
        assert_eq!(percents(&before, &[(60, 200), (50, 200)]), Some(vec![50.0, 0.0]));
        assert_eq!(percents(&before, &[(10, 100), (51, 103)]), Some(vec![0.0, 33.3]));
        assert_eq!(percents(&before, &[(60, 200)]), None);
    }
}
