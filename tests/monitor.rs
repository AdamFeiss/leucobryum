use app::monitor::{CpuTimes, cpu_percent, parse_cpu_stat, parse_meminfo, parse_proc_stat, runner_part};
use laravel::testing::prelude::*;

#[test]
fn cpu_lines_give_the_total_then_each_core() {
    let text =
        "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 60 0 20 400 20 0 0 0 0 0\ncpu1 40 0 30 400 30 0 0 0 0 0\nintr 1 2 3";
    let cpus = parse_cpu_stat(text);
    assert_eq!(cpus.len(), 3);
    assert_eq!(cpus[0], CpuTimes { total: 1000, idle: 850 });
}

#[test]
fn cpu_percent_is_the_busy_share_between_two_readings() {
    let before = CpuTimes { total: 1000, idle: 800 };
    let now = CpuTimes { total: 1200, idle: 900 };
    assert!((cpu_percent(before, now) - 50.0).abs() < 1e-9);
    assert_eq!(cpu_percent(now, now), 0.0);
}

#[test]
fn meminfo_used_is_total_minus_available() {
    let text = "MemTotal:       16384000 kB\nMemFree:         1000000 kB\nMemAvailable:    8192000 kB\nSwapTotal:       2048000 kB\nSwapFree:        1024000 kB\n";
    let memory = parse_meminfo(text);
    assert_eq!((memory.total_mb, memory.used_mb), (16000, 8000));
    assert_eq!((memory.swap_total_mb, memory.swap_used_mb), (2000, 1000));
}

#[test]
fn a_process_name_with_spaces_and_brackets_is_parsed() {
    let line = "4242 (my (odd) app) S 1 4242 4242 0 -1 4194560 100 0 0 0 30 12 0 0 20 0 7 0 12345 1000000 2500 18446744073709551615";
    let stat = parse_proc_stat(line).unwrap();
    assert_eq!(stat.pid, 4242);
    assert_eq!(stat.comm, "my (odd) app");
    assert_eq!(stat.ppid, 1);
    assert_eq!(stat.ticks, 42);
    assert_eq!(stat.threads, 7);
    assert_eq!(stat.rss_bytes, 2500 * 4096);
    assert!(parse_proc_stat("garbage").is_none());
}

#[test]
fn the_parts_of_the_launcher_are_told_apart() {
    assert_eq!(runner_part("/x/leucobryum jar:start --no-browser"), "launcher");
    assert_eq!(runner_part("/x/leucobryum schedule:work"), "schedule");
    assert_eq!(runner_part("/x/leucobryum agents:supervise"), "agents");
    assert_eq!(runner_part("/x/leucobryum"), "web");
}

#[laravel::test]
async fn the_monitor_endpoint_reports_the_system_and_its_processes(app: Application) {
    app.get("/api/monitor").await.assert_ok();
    // The second reading has CPU shares to compare with the first.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let response = app.get("/api/monitor").await;
    response.assert_ok();
    let json = response.json();
    assert!(json["memory"]["total_mb"].as_u64().unwrap() > 0);
    assert!(!json["cores"].as_array().unwrap().is_empty());
    assert!(json["processes"].as_array().is_some());
    assert!((0.0..=100.0).contains(&json["cpu"].as_f64().unwrap()));
}
