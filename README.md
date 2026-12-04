# leucobryum

Polls Jira for tickets assigned to you. For each ticket you approve, it runs a tracked Claude CLI agent.
A web UI shows agent status, takes input for stalled agents, and pauses, resumes or spawns runs.

Stack: Laravel for Rust, PostgreSQL, Inertia + Vue 3 + `@aug/digisuite-ui-bundle`.
The `@aug` npm scope needs the GitLab registry (`~/.npmrc`).

## Develop

    docker compose up -d postgres
    npm install
    cargo run -- migrate
    npm run dev

Tests: `cargo test`, `npm run types:check`.
