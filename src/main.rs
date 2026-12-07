use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The name `ps`, `top` and `htop` show for the process, by the command it runs. Without it every process of the
/// runner is called `jira-agent-runn`, because the kernel cuts the executable name to 15 characters.
fn process_name(command: Option<&str>) -> Option<&'static str> {
    match command {
        None => Some("jar-web"),
        Some("jar:start") => Some("jar-runner"),
        Some("schedule:work") => Some("jar-schedule"),
        Some("agents:supervise") => Some("jar-agents"),
        Some("queue:work") => Some("jar-queue"),
        Some(_) => None,
    }
}

#[cfg(target_os = "linux")]
fn name_process() {
    let command = std::env::args().nth(1);
    if let Some(name) = process_name(command.as_deref()) {
        let name = std::ffi::CString::new(name).expect("no NUL in a fixed name");
        // Called on the main thread, whose name is the process name.
        unsafe { libc::prctl(libc::PR_SET_NAME, name.as_ptr()) };
    }
}

#[cfg(not(target_os = "linux"))]
fn name_process() {}

fn main() -> ExitCode {
    name_process();
    app::configure().run()
}
