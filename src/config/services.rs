use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// Jira Cloud credentials. Optional so the app boots without them; the poller reports a clear error instead.
#[derive(Debug, Clone, Section)]
pub struct Jira {
    #[env("JIRA_BASE_URL")]
    pub base_url: Option<String>,
    #[env("JIRA_EMAIL")]
    pub email: Option<String>,
    #[env("JIRA_API_TOKEN")]
    pub api_token: Option<String>,
}

/// Where agents run and how the runner is reached. Every field has a default.
#[derive(Debug, Clone, Section)]
pub struct Agents {
    #[env("CLAUDE_BIN")]
    pub claude_bin: Option<String>,
    #[env("JAR_WORKSPACE_ROOT")]
    pub workspace_root: Option<String>,
    #[env("JAR_REPOS_ROOT")]
    pub repos_root: Option<String>,
    #[env("JAR_PYMIDDLEWARE_DIR")]
    pub pymiddleware_dir: Option<String>,
    #[env("JAR_GLAB_BIN")]
    pub glab_bin: Option<String>,
    #[env("JAR_PUBLIC_URL")]
    pub public_url: Option<String>,
    #[env("APP_URL")]
    pub app_url: Option<String>,
    #[env("SERVER_PORT")]
    pub server_port: Option<u16>,
    #[env("JAR_PERMISSION_TIMEOUT_SECS")]
    pub permission_timeout_secs: Option<u64>,
    /// The editor "Open in editor" starts. Default `code` (VS Code).
    #[env("JAR_EDITOR_BIN")]
    pub editor_bin: Option<String>,
    /// Comma separated style guide files that go into every agent's system prompt.
    #[env("JAR_SKILL_FILES")]
    pub skill_files: Option<String>,
    /// Where the Skills page reads and writes the user's Claude skills. Default `~/.claude/skills`.
    #[env("JAR_CLAUDE_SKILLS_DIR")]
    pub claude_skills_dir: Option<String>,
}

fn home(rest: &str) -> String {
    format!("{}/{rest}", std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

impl Agents {
    pub fn claude(&self) -> String {
        self.claude_bin.clone().unwrap_or_else(|| "claude".into())
    }
    pub fn glab(&self) -> String {
        self.glab_bin.clone().unwrap_or_else(|| "glab".into())
    }
    pub fn workspace(&self) -> String {
        self.workspace_root.clone().unwrap_or_else(|| home("jar-workspaces"))
    }
    pub fn repos(&self) -> String {
        self.repos_root.clone().unwrap_or_else(|| home("gitlab"))
    }
    pub fn pymiddleware(&self) -> String {
        self.pymiddleware_dir
            .clone()
            .unwrap_or_else(|| home("gitlab/pymiddleware"))
    }
    /// Where agents reach the runner's MCP endpoint: `JAR_PUBLIC_URL`, else `APP_URL`, else localhost.
    pub fn public(&self) -> String {
        self.public_url.clone().unwrap_or_else(|| self.ui_url())
    }

    /// The address of the web UI.
    pub fn ui_url(&self) -> String {
        self.app_url
            .clone()
            .unwrap_or_else(|| format!("http://localhost:{}", self.server_port.unwrap_or(8000)))
    }
    /// The style guides for agents: the caveman skill and the technical writing skill, unless `JAR_SKILL_FILES` says
    /// otherwise. An empty value turns them off.
    pub fn skills(&self) -> Vec<String> {
        match &self.skill_files {
            Some(list) => list
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(String::from)
                .collect(),
            None => vec![
                "~/.claude/plugins/marketplaces/caveman/plugins/caveman/skills/caveman/SKILL.md".into(),
                "~/gitlab/personal-claude/skills/technical-writing-style/SKILL.md".into(),
                "~/gitlab/personal-claude/skills/technical-writing-style/REFERENCE.md".into(),
            ],
        }
    }
    pub fn claude_skills(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(self.claude_skills_dir.clone().unwrap_or_else(|| home(".claude/skills")))
    }
    pub fn editor(&self) -> String {
        self.editor_bin.clone().unwrap_or_else(|| "code".into())
    }
    pub fn permission_timeout(&self) -> u64 {
        self.permission_timeout_secs.unwrap_or(600)
    }
}
