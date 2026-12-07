# Leucobryum 1.0.0

First release. Leucobryum turns your assigned Jira tickets into agent runs on your own machine. A Claude agent works each ticket in its own git worktree, asks you when it is unsure, and moves the ticket through your Jira workflow. This release is the runner: a web UI, the Jira poller and the agent supervisor. The desktop app is a separate repository, `leucobryum-desktop`.

## Highlights

**Inbox and runs**

- The inbox polls Jira every 5 minutes. A ticket that Jira marks as finished leaves the inbox on its own.
- Each ticket has an actions menu: start agent, start custom agent, mark done, mark won't do, dismiss. The menu also works for a selection. Mark done and won't do walk the ticket through the intermediate statuses your workflow requires.
- A run can continue an existing branch or merge request, including its open review threads.
- You can edit or delete a run that is not running, and add optional Claude CLI flags when you create one.
- You can message a finished run. Its agent session continues in a recreated worktree.
- Questions and approvals go through the UI.
- The run page hides the push button once the merge request is merged or closed. State badges separate running, completed and waiting for input (pulsing).

**Instances**

- Run named instances, each with its own database `jar_<name>`, root directory, port and mode (`local` or `remote`).
- Migrations run automatically when the runner starts.
- `jar:drop` deletes an instance database.

**Connectors and tools**

- Jira and GitLab connectors with write-only tokens and configurable workflow steps.
- A Skills page lists, creates, edits and deletes local Claude skills.
- A Logs page with levels, sources and search. Browser errors show as toasts.
- A dashboard with run cards and a system monitor. The runner's processes have distinct names: `jar-runner`, `jar-web`, `jar-schedule`, `jar-agents`, `jar-queue`.
- Dark mode.

## Install

Download `leucobryum-1.0.0-linux-x86_64.tar.gz`, check it against `SHA256SUMS`, and unpack it. Run the binary from the unpacked directory, because it reads `public/build/` and `resources/views/` from the working directory.

    tar xzf leucobryum-1.0.0-linux-x86_64.tar.gz && cd leucobryum-1.0.0-linux-x86_64
    cp .env.example .env     # set DATABASE_URL and JIRA_*, then: ./leucobryum key:generate
    ./leucobryum jar:start

Requirements: a running Postgres server, and `claude`, `git` and `glab` on your PATH. `docker` is optional.

## Known limits

- **`--mode remote` has no access control.** Use it on a trusted network only.
- **Linux x86_64 only.** The system monitor reads `/proc`.
- **The Jira defaults assume a German workflow** ("In Arbeit", "Fertig"). You can change them in the Jira connector settings.

## Upgrading from pre-release builds

The binary is now `leucobryum`, and the systemd unit is `deploy/leucobryum.service`.
