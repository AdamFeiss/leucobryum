# leucobryum

Polls Jira for tickets assigned to you. Every ticket you approve gets a tracked Claude CLI agent in its own git worktree.
A web UI shows each agent's status and activity, takes your answers when an agent is stuck, and pauses, resumes, cancels or starts runs.

Stack: Laravel for Rust, PostgreSQL, Inertia + Vue 3 + `@aug/digisuite-ui-bundle`.
The `@aug` npm scope needs the GitLab registry in `~/.npmrc`.

## How it works

1. `schedule:work` polls Jira every 5 minutes (JQL is a setting). New tickets land in the **Inbox** as `pending`.
2. **Start agent** creates a run. The supervisor (`agents:supervise`) picks it up, up to the concurrency cap.
3. **Triage**: a read-only `claude -p` decides repo, kind (`explore` or `implement`) and pymiddleware app.
4. **Workspace**: a git worktree `feature/<key>-<slug>` below `JAR_WORKSPACE_ROOT`. For a pymiddleware app that is running,
   also a sidecar container from the same image with the worktree mounted and its own database (`<db>_<key>`).
5. **Agent**: `claude -p --output-format stream-json`, wired to a per-run MCP endpoint (`/api/mcp/runs/<token>`) with the tools
   `report_progress`, `ask_user`, `submit_result` and the permission prompt `approve`. Anything outside the allowed-tools
   list asks you in the UI.
6. **Jira**: the ticket moves to the start status when work begins and to the review status when it ends.
   `explore` tickets also get a comment with the findings. Statuses are settings.

Runs are controlled through `desired_state` in the database. The supervisor reconciles, so a restart loses no state.
Runs that were active during a restart come back as `paused`; press Resume.

## Develop

    docker compose up -d postgres
    cp .env.example .env             # then set JIRA_* and run: cargo run -- key:generate
    npm install && npm run build
    cargo run -- migrate

    cargo run                        # web UI on http://localhost:8000
    cargo run -- schedule:work       # Jira polling, stall detection
    cargo run -- agents:supervise    # starts and drives the agents

`cargo run -- jira:sync` polls once. Tests: `cargo test`, `npm run types:check`.

## Notes

- No login yet. Bind to localhost only.
- Agents run with your Claude Code settings and hooks. `JIRA_*` and `DATABASE_URL` are removed from their environment.
- Teardown removes the sidecar container and its database. The worktree stays for review.
- "Push & open MR" runs `git push -o merge_request.create` for the run's branch.
