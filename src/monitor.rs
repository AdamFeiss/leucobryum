//! System and process figures for the dashboard's monitor, read from `/proc` (Linux).
//! CPU shares need two readings, so the sampler keeps the previous one.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;

/// Kernel clock ticks per second and memory page size. Fixed on Linux for all common builds.
const TICKS_PER_SECOND: f64 = 100.0;
const PAGE_BYTES: u64 = 4096;

/// Jiffies of one CPU line of `/proc/stat`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CpuTimes {
    pub total: u64,
    pub idle: u64,
}

/// `cpu` and `cpuN` lines of `/proc/stat`, in order: the total first, then each core.
pub fn parse_cpu_stat(text: &str) -> Vec<CpuTimes> {
    text.lines()
        .filter(|l| l.starts_with("cpu"))
        .filter_map(|line| {
            let numbers: Vec<u64> = line.split_whitespace().skip(1).filter_map(|n| n.parse().ok()).collect();
            if numbers.len() < 5 {
                return None;
            }
            // idle + iowait count as idle. guest time is already inside user time.
            let idle = numbers[3] + numbers[4];
            let total = numbers.iter().take(8).sum();
            Some(CpuTimes { total, idle })
        })
        .collect()
}

/// Busy share, 0 to 100, between two readings of the same CPU.
pub fn cpu_percent(before: CpuTimes, now: CpuTimes) -> f64 {
    let total = now.total.saturating_sub(before.total);
    if total == 0 {
        return 0.0;
    }
    let idle = now.idle.saturating_sub(before.idle);
    ((total - idle.min(total)) as f64 / total as f64) * 100.0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Memory {
    pub total_mb: u64,
    pub used_mb: u64,
    pub swap_total_mb: u64,
    pub swap_used_mb: u64,
}

/// `/proc/meminfo`. "Used" is total minus available, the same as `free` and btop.
pub fn parse_meminfo(text: &str) -> Memory {
    let kb = |name: &str| -> u64 {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .unwrap_or(0)
    };
    let mb = |kb: u64| kb / 1024;
    Memory {
        total_mb: mb(kb("MemTotal")),
        used_mb: mb(kb("MemTotal").saturating_sub(kb("MemAvailable"))),
        swap_total_mb: mb(kb("SwapTotal")),
        swap_used_mb: mb(kb("SwapTotal").saturating_sub(kb("SwapFree"))),
    }
}

/// The fields of `/proc/<pid>/stat` that the monitor uses.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcStat {
    pub pid: u32,
    pub comm: String,
    pub ppid: u32,
    /// user + system ticks.
    pub ticks: u64,
    pub threads: u32,
    pub rss_bytes: u64,
}

/// One `/proc/<pid>/stat` line. The command name sits in parentheses and may itself contain spaces or parentheses.
pub fn parse_proc_stat(line: &str) -> Option<ProcStat> {
    let open = line.find('(')?;
    let close = line.rfind(')')?;
    let pid = line[..open].trim().parse().ok()?;
    let comm = line[open + 1..close].to_string();
    // After the name: state ppid pgrp session tty tpgid flags minflt cminflt majflt cmajflt utime stime ...
    let rest: Vec<&str> = line[close + 1..].split_whitespace().collect();
    let num = |i: usize| -> Option<u64> { rest.get(i)?.parse().ok() };
    Some(ProcStat {
        pid,
        comm,
        ppid: num(1)? as u32,
        ticks: num(11)? + num(12)?,
        threads: num(17)? as u32,
        rss_bytes: num(21)?.saturating_mul(PAGE_BYTES),
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub cmd: String,
    /// `runner` (a part of `jar:start`), `agent` (an agent or something it started) or `system`.
    pub kind: &'static str,
    pub run_id: Option<i64>,
    pub cpu: f64,
    pub mem_mb: f64,
    pub threads: u32,
}

/// What the previous reading saw.
struct Previous {
    at: Instant,
    cpus: Vec<CpuTimes>,
    ticks: HashMap<u32, u64>,
}

static PREVIOUS: Mutex<Option<Previous>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Snapshot {
    pub cpu: f64,
    pub cores: Vec<f64>,
    pub memory: Memory,
    pub load: [f64; 3],
    pub uptime_seconds: u64,
    pub processes: Vec<Process>,
}

/// Short label of one of this program's own processes, from its arguments.
pub fn runner_part(cmdline: &str) -> &'static str {
    if cmdline.contains("jar:start") {
        "launcher"
    } else if cmdline.contains("schedule:work") {
        "schedule"
    } else if cmdline.contains("agents:supervise") {
        "agents"
    } else {
        "web"
    }
}

/// Takes a reading. `runs` maps the pid of each active run's agent to the run id.
pub fn snapshot(runs: &HashMap<u32, i64>) -> Snapshot {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let cpus = parse_cpu_stat(&read("/proc/stat"));
    let memory = parse_meminfo(&read("/proc/meminfo"));
    let load: Vec<f64> = read("/proc/loadavg")
        .split_whitespace()
        .take(3)
        .filter_map(|v| v.parse().ok())
        .collect();
    let uptime_seconds = read("/proc/uptime")
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;

    let mut stats: Vec<ProcStat> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            if let Some(stat) = parse_proc_stat(&read(&format!("/proc/{pid}/stat"))) {
                stats.push(stat);
            }
        }
    }

    let now = Instant::now();
    let mut guard = PREVIOUS.lock().unwrap_or_else(|e| e.into_inner());
    let (cpu, cores, elapsed, before_ticks) = match guard.as_ref() {
        Some(prev) => {
            let pct: Vec<f64> = cpus
                .iter()
                .zip(&prev.cpus)
                .map(|(now, before)| cpu_percent(*before, *now))
                .collect();
            let elapsed = now.duration_since(prev.at).as_secs_f64();
            (
                pct.first().copied().unwrap_or(0.0),
                pct.into_iter().skip(1).collect(),
                elapsed,
                prev.ticks.clone(),
            )
        }
        None => (0.0, vec![0.0; cpus.len().saturating_sub(1)], 0.0, HashMap::new()),
    };
    *guard = Some(Previous {
        at: now,
        cpus,
        ticks: stats.iter().map(|s| (s.pid, s.ticks)).collect(),
    });
    drop(guard);

    // Which processes belong to the runner? Its own parts, the agents of active runs and their children.
    let children: HashMap<u32, Vec<u32>> = stats.iter().fold(HashMap::new(), |mut m, s| {
        m.entry(s.ppid).or_default().push(s.pid);
        m
    });
    let mut agent_of: HashMap<u32, i64> = HashMap::new();
    for (&pid, &run_id) in runs {
        let mut stack = vec![pid];
        while let Some(p) = stack.pop() {
            if agent_of.insert(p, run_id).is_none() {
                stack.extend(children.get(&p).into_iter().flatten().copied());
            }
        }
    }
    let own_exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let own_comm: String = own_exe.chars().take(15).collect();

    let mut chosen: HashSet<u32> = HashSet::new();
    let mut processes: Vec<Process> = Vec::new();
    for s in &stats {
        let cpu_share = match (before_ticks.get(&s.pid), elapsed > 0.0) {
            (Some(before), true) => s.ticks.saturating_sub(*before) as f64 / (elapsed * TICKS_PER_SECOND) * 100.0,
            _ => 0.0,
        };
        let cmd: String = read(&format!("/proc/{}/cmdline", s.pid))
            .replace('\0', " ")
            .trim()
            .chars()
            .take(120)
            .collect();
        let (kind, run_id) = if let Some(run_id) = agent_of.get(&s.pid) {
            ("agent", Some(*run_id))
        } else if !own_comm.is_empty() && s.comm == own_comm {
            ("runner", None)
        } else {
            ("system", None)
        };
        if kind != "system" {
            chosen.insert(s.pid);
        }
        let name = if kind == "runner" {
            runner_part(&cmd).to_string()
        } else {
            s.comm.clone()
        };
        processes.push(Process {
            pid: s.pid,
            name,
            cmd,
            kind,
            run_id,
            cpu: (cpu_share * 10.0).round() / 10.0,
            mem_mb: (s.rss_bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0,
            threads: s.threads,
        });
    }
    // The runner's own processes first, then the busiest others like btop's list.
    let (mut mine, mut others): (Vec<Process>, Vec<Process>) =
        processes.into_iter().partition(|p| chosen.contains(&p.pid));
    mine.sort_by(|a, b| a.kind.cmp(b.kind).then(b.cpu.total_cmp(&a.cpu)));
    others.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem_mb.total_cmp(&a.mem_mb)));
    others.truncate(8);
    mine.extend(others);

    Snapshot {
        cpu,
        cores,
        memory,
        load: [
            load.first().copied().unwrap_or(0.0),
            load.get(1).copied().unwrap_or(0.0),
            load.get(2).copied().unwrap_or(0.0),
        ],
        uptime_seconds,
        processes: mine,
    }
}
