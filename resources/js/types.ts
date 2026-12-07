export interface Ticket {
    id: number;
    jira_key: string;
    summary: string;
    jira_status: string;
    assignee: string | null;
    url: string;
}

export interface Run {
    id: number;
    ticket_id: number | null;
    ticket?: Ticket | null;
    prompt: string;
    state: string;
    desired_state: string;
    stalled: boolean;
    session_id: string | null;
    flags: string | null;
    triage: { repo: string; kind: string; app: string | null; plan: string } | null;
    worktree_path: string | null;
    branch: string | null;
    container_name: string | null;
    db_name: string | null;
    input_tokens: number;
    output_tokens: number;
    cost_usd: number;
    error: string | null;
    started_at: string | null;
    last_event_at: string | null;
    finished_at: string | null;
    result: { summary_md?: string; findings_md?: string } | null;
    existing: {
        branch: string | null;
        pushed_at?: string;
        mr: { iid: number; title: string; state: string; web_url: string; source_branch: string } | null;
    } | null;
}

export interface RunTask {
    id: number;
    title: string;
    status: 'pending' | 'in_progress' | 'done';
}

export interface RunEvent {
    id: number;
    seq: number;
    kind: string;
    payload: Record<string, any>;
    created_at: string;
}

export interface InputRequest {
    id: number;
    kind: 'question' | 'permission';
    question: string;
    options: string[] | null;
    answer: string | null;
}

export const TERMINAL = ['completed', 'failed', 'cancelled'];

export interface WorkflowStep {
    id: string;
    event: string;
    action: string;
    enabled: boolean;
    params: Record<string, string | boolean | null>;
}

export interface ConfigField {
    key: string;
    label: string;
    placeholder?: string;
    wide?: boolean;
}

export interface ParamField {
    key: string;
    label: string;
    placeholder?: string;
    type?: 'bool';
}

export interface ConnectorKind {
    label: string;
    config: ConfigField[];
    token_label: string;
    actions: { id: string; label: string; params: ParamField[] }[];
}

export interface Catalog {
    events: { id: string; label: string }[];
    kinds: Record<string, ConnectorKind>;
}

export interface ConnectorState {
    kind: string;
    enabled: boolean;
    config: Record<string, string>;
    token_set: boolean;
    workflow: WorkflowStep[];
}

export interface SkillSummary {
    name: string;
    description: string;
    /** Files besides SKILL.md. */
    files: number;
}

export interface Skill {
    name: string;
    content: string;
    files: string[];
}
