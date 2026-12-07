# leucobryum

Polls Jira for tickets assigned to you. Every ticket you approve gets a tracked Claude CLI agent in its own git worktree.
A web UI shows each agent's status and activity, takes your answers when an agent is stuck, and pauses, resumes, cancels or starts runs.

Stack: Laravel for Rust, PostgreSQL, Inertia + Vue 3 + shadcn-vue (Tailwind v4).

## Architecture

The product has two parts: the **desktop app** (a Tauri window, repository `leucobryum-desktop`) and the **runner backend** (this repository).
The desktop app keeps a list of instances. An instance is either local or remote.

```mermaid
flowchart LR
    subgraph Desktop["Machine of the user"]
        App["Desktop app (Tauri)<br/>instances.json: saved instances"]
        subgraph Local["Local instance (Linux)"]
            RL["leucobryum jar:start<br/>--instance a --root ~/jar/a"]
            AL["Agents: claude -p in git worktrees"]
            RL --> AL
        end
        PG[("Postgres server<br/>jar_a, jar_b, ...")]
    end
    subgraph Server["Other machine in the network"]
        RR["leucobryum jar:start<br/>--instance team --mode remote"]
        AR["Agents: claude -p in git worktrees"]
        PGR[("Postgres server<br/>jar_team")]
        RR --> AR
        RR --> PGR
    end
    Jira[("Jira Cloud")]
    GL[("GitLab")]

    App -- "starts and opens http://localhost:port" --> RL
    App -- "opens http://host:port" --> RR
    RL --> PG
    RL & RR -- "poll tickets, move status" --> Jira
    AL & AR -- "push, merge requests (glab)" --> GL
```

| Part                 | Where it runs                            | Owns                                                         |
| -------------------- | ---------------------------------------- | ------------------------------------------------------------ |
| Desktop app          | User's machine                           | List of instances, window. Starts local runners. No secrets. |
| Runner (`jar:start`) | Local: user's machine. Remote: any host. | Web UI, Jira polling, agent supervisor                       |
| Postgres             | One shared server per host               | One database per instance (`jar_<name>`)                     |
| Agents               | Same host as their runner                | Claude, `glab` and git logins of that host's user            |

Instance state lives in the instance root: `<root>/.jar/.env` (Jira credentials and other settings), `<root>/.jar/runtime.log` and `<root>/workspaces/` (git worktrees).
Secrets stay on the host that runs the runner. The desktop app never stores them.

### Instances

    leucobryum jar:start --instance team --root ~/jar/team --mode local --port 8001

| Option                 | Meaning                                                                                           |
| ---------------------- | ------------------------------------------------------------------------------------------------- |
| `--instance <name>`    | Name of the instance (`a-z`, `0-9`, `-`, `_`). It sets the database `jar_<name>`. Needs `--root`. |
| `--root <dir>`         | Root directory of the instance. The runner creates it.                                            |
| `--mode local\|remote` | `local` listens on `127.0.0.1`. `remote` listens on all interfaces. Default: `local`.             |
| `--port <port>`        | Port of the web UI. Default: `SERVER_PORT`, else `8000`.                                          |
| `--database-url <url>` | Use this database instead of `jar_<name>`.                                                        |

At start, the runner creates the database `jar_<name>` on the Postgres server named in `DATABASE_URL` if it does not exist, applies the migrations, and then starts the parts.
Settings from `<root>/.jar/.env` override the defaults. The options above override both.
`--mode remote` has no access control yet. Use it on a trusted network only.

## How it works

1. `schedule:work` polls Jira every 5 minutes (JQL is a setting). New tickets land in the **Inbox** as `pending`.
2. **Start agent** creates a run. The supervisor (`agents:supervise`) picks it up, up to the concurrency cap.
3. **Triage**: a read-only `claude -p` decides repo, kind (`explore` or `implement`) and pymiddleware app.
4. **Workspace**: a git worktree below `JAR_WORKSPACE_ROOT`. If the ticket already has work, the agent continues it: an open
   merge request (found with `glab`, which holds your GitLab login) names the branch, otherwise a remote branch containing the
   ticket key is used. Else a new `feature/<key>-<slug>` is created. The first prompt then also carries the Jira status and
   comments and the open review threads of the merge request. A ticket already in a status listed under
   "do not move" (default `Review`) keeps its status. For a pymiddleware app that is running,
   also a sidecar container from the same image with the worktree mounted and its own database (`<db>_<key>`).
5. **Agent**: `claude -p --output-format stream-json`, wired to a per-run MCP endpoint (`/api/mcp/runs/<token>`) with the tools
   `report_progress`, `ask_user`, `submit_result` and the permission prompt `approve`. Anything outside the allowed-tools
   list asks you in the UI.
6. **Jira**: the ticket moves to the start status when work begins and to the review status when it ends.
   `explore` tickets also get a comment with the findings. The statuses and steps are the workflow of the Jira connector (see Connectors).

Runs are controlled through `desired_state` in the database. The supervisor reconciles, so a restart loses no state.
Stopping the supervisor pauses running agents and kills their processes; they resume on the next start.
Runs left active by a crash are recovered the same way.

## Develop

    docker compose up -d postgres
    cp .env.example .env             # then set JIRA_* and run: cargo run -- key:generate
    npm install && npm run build
    cargo run -- migrate

    cargo run -- jar:start           # web UI, Jira polling and the agent supervisor together

`jar:start` runs this executable three times (`web`, `schedule:work`, `agents:supervise`), prefixes each line with the part's
name and restarts a part that crashes. The combined output also goes to `storage/logs/runtime.log` (`JAR_LOG_FILE` moves it) and shows on the **Logs** page, with levels (`debug`, `info`, `warn`, `error`), sources and search. The parts log as JSON; `JAR_LOG_LEVEL` (default `info,app=debug`, same syntax as `RUST_LOG`) picks what they write. The page shows `info` and above by default. Ctrl+C or SIGTERM stops all of them. `--no-web`, `--no-schedule` and `--no-agents`
leave a part out. Once the web server answers, it opens the UI in your default browser (`--no-browser` to skip).
The UI listens on `127.0.0.1:8000`; change it with `SERVER_PORT` and `APP_URL` in `.env`. You can also run the parts yourself: `cargo run`, `cargo run -- schedule:work`, `cargo run -- agents:supervise`.

## Dashboard monitor

The runs page has a btop-like monitor on the right: CPU history and per-core meters, memory and swap, and a process list. The
process list shows the runner's own parts (`web`, `schedule`, `agents`), each active agent with the processes it started (linked
to its run) and the busiest other processes. It reads `/proc`, so it works on Linux only, and polls `GET /api/monitor` every 2 seconds.

Run cards show the push and merge request state next to the run state (`pushed`, `MR !290 open`, `merged`, `closed`). The
scheduler asks GitLab about open merge requests every five minutes.

## Style guides for agents

Every agent gets the caveman skill and the technical writing skill in its system prompt, read from these files by default:
`~/.claude/plugins/marketplaces/caveman/plugins/caveman/skills/caveman/SKILL.md` and
`~/gitlab/personal-claude/skills/technical-writing-style/{SKILL,REFERENCE}.md`. Set `JAR_SKILL_FILES` to a comma separated list
of other files, or to an empty value to turn them off. The guides apply to the agent's messages to you; commit messages, code
and Jira comments stay plain technical English. A file that is missing is skipped with a warning in the log.

## UI development

| Command                                      | What it gives you                                                                                                                                                                                                     |
| -------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `npm run dev:ui`                             | Both mock servers at once: the runner pages (http://localhost:5174) and the desktop start page (http://localhost:5175). No Rust, no database.                                                                         |
| `npm run dev:mock`                           | Only the runner pages with mock data.                                                                                                                                                                                 |
| `npm run dev:launcher`                       | Only the start page of the desktop app. Outside the desktop app its commands are simulated (`launcher/mock.ts`, state in `localStorage`). A name that starts with `fail` shows the error path.                        |
| `npm run dev:vite`                           | Vite for the real server. With `public/hot` present, the Rust server loads its assets from Vite, so pages hot-reload against real data. Stop Vite before you run a production build: it removes `public/hot` on exit. |
| `npm run mock:check`                         | Compares the props of the mock server with the real server and lists the differences (see below).                                                                                                                     |
| `make dev-ui` in `leucobryum-desktop` | The desktop window with hot reload for the start page and for the runner pages, against a real runner.                                                                                                                |

### Mock data

```
npm run dev:mock    # http://localhost:5174, no Rust server and no database
```

`mock/` serves every page with the same props as the Rust handlers, using the Inertia protocol, and keeps state in memory.
Actions work: approve or dismiss tickets, answer permissions and questions, pause, resume, cancel, retry, settings with validation errors.
Running runs get a new event every 3 seconds and the log grows, so polling and follow mode can be tried.
The seed data (`mock/data.ts`) has a run in every state, including one with two stacked permission requests and a question.
`/__mock/reset` restores the seed data. When a handler's props change, change `mock/routes.ts` too.

`/gallery` (mock server only, `resources/js/pages/Gallery.vue`) shows the components in every state next to each other, in light and dark theme. Add a component there when you add one.

### Keeping the mock in step

`npm run mock:check` fetches the same pages from a running mock server and a running real runner and compares the props:

    npm run dev:mock
    cargo run -- jar:start --no-agents --no-schedule     # or any running runner
    npm run mock:check [real-url] [mock-url]             # defaults: http://127.0.0.1:8000 and http://localhost:5174

It reports props the mock lacks (only those whose name appears in `resources/js`), and props the mock has but the server does not send. The exit code is 1 when it finds a difference.
Empty lists and `null` values have no shape, so a real database with a few runs gives a stricter check.

### Run it as a service

`deploy/leucobryum.service` is a systemd user unit. The steps are in its header:

    cargo build --release && npm run build
    cp deploy/leucobryum.service ~/.config/systemd/user/
    systemctl --user daemon-reload && systemctl --user enable --now leucobryum

`cargo run -- jira:sync` polls once. Tests: `cargo test`, `npm run types:check`.

## Connectors

The **Connectors** page sets up the services the runner works with, per instance: Jira and GitLab. Each connector has three parts, each with its own form:

| Part        | What it holds                                                                                                                                                                                                                                                                                                     |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Settings    | Non-secret values: Jira address, account email, the JQL, the statuses a ticket may pass through; the GitLab host. Also an on/off switch.                                                                                                                                                                          |
| Credentials | The token. It is stored encrypted with `APP_KEY` in the instance database and is never sent back to the browser (the page only shows "stored"). A new token needs its own submission and a confirmation word: the instance name, or `confirm` when there is no instance. A saved token applies without a restart. |
| Workflow    | An ordered list of steps: **when** (a run starts working, a run completes) **then** an action of the connector, with its settings. Steps can be switched off, reordered, added and removed. "Reset to preset" restores the starting workflow.                                                                     |

Actions today:

| Connector | Action                                   | Settings                                                                                                       |
| --------- | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| Jira      | Move the ticket to a status              | status; leave the ticket alone when it is in these statuses; skip an implement run without commits             |
| Jira      | Comment the findings on the ticket       | run kinds (default `explore`)                                                                                  |
| GitLab    | Push the branch and open a merge request | none; GitLab opens the merge request for a new branch, and a branch with an open merge request is only updated |

A new connector starts with the workflow the runner used before connectors existed. For Jira that is: move to the start status when work begins (not when the ticket is in `Review`), comment the findings of an explore run, move to `Review` when it completes (not for an implement run without commits). The values come from the old settings and `JIRA_*`. For GitLab the merge request step starts **switched off**, because the branch was pushed by hand with the _Push & open MR_ button, which still works.

On the Connectors page, a service that already works without a connector shows as **Working**, with what the runner found (`JIRA_*`, or the login `glab auth status` reports). "Manage here" turns it into a connector with those values; nothing changes until you edit it.

Without a Jira connector the runner behaves as before: `JIRA_*` for the credentials and the preset workflow. A connector's token wins over `JIRA_API_TOKEN`; values the connector leaves empty are filled from `JIRA_*`. With a GitLab token, `glab` gets it as `GITLAB_TOKEN`, also in the agents' own `glab` calls; without one, `glab` keeps using its own login.
The Settings page now only holds the agent settings (parallel agents, stall time, allowed tools, YOLO).

## Jira transitions

Jira allows only the next step from a status (Entwurf goes to Ready for Development, not to In Arbeit). The runner walks through the statuses in the Jira connector's setting "Statuses a ticket may pass through" (default `Ready for Development,In Arbeit`) until the target status is offered. If no step fits, the runner posts nothing and reports it.

## Notes

- No login yet. Bind to localhost only.
- Agents run with your Claude Code settings and hooks. `JIRA_*` and `DATABASE_URL` are removed from their environment.
- Teardown removes the sidecar container and its database. When a run completes, its worktree is removed too (git refuses if it has uncommitted changes, then it stays and the run says so), so the branch is a normal branch of the repository that you can check out there. Failed and cancelled runs keep their worktree for review. Push & open MR works from the repository after that. **Open in VS Code** checks the branch out in the repository (not if it has uncommitted changes) and starts `JAR_EDITOR_BIN` (default `code`) on this machine.
- "Push & open MR" runs `git push -o merge_request.create` for the run's branch.
