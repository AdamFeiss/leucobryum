// In-memory mock state for the UI dev server. Shapes mirror what the Rust handlers send.
import type { InputRequest, Run, RunEvent, RunTask, Ticket } from '../resources/js/types';

export interface LogLine {
    ts: number;
    source: string;
    text: string;
}

export interface Inbox extends Ticket {
    inbox_state: 'pending' | 'approved' | 'dismissed';
    description: string;
}

export interface RunData {
    run: Run;
    tasks: RunTask[];
    events: RunEvent[];
    inputs: InputRequest[];
    diff_stat: string | null;
}

export interface State {
    nextId: number;
    tickets: Inbox[];
    runs: RunData[];
    logs: LogLine[];
    settings: Record<string, string | number>;
}

const minutes = (n: number) => new Date(Date.now() - n * 60_000).toISOString();
const ago = (n: number) => Date.now() - n * 60_000;

const STATUSES = ['To Do', 'In Arbeit', 'Review', 'Blocked'];
const SUMMARIES = [
    'Dokumentensuche: Kurzbeschreibung in der Übersicht anzeigen',
    'Rechnungseingang: Duplikate beim Import erkennen',
    'Mandantenwechsel verliert den Filter',
    'Export als CSV bricht bei Umlauten ab',
    'Darlehen: Zinsberechnung bei Schaltjahr prüfen',
    'Benutzerrollen im Admin-Bereich überarbeiten',
    'Exploration: warum ist die Suche auf Prod langsam?',
    'Upload großer PDFs läuft in ein Timeout',
];

export function makeTicket(id: number, key: string, summary: string, status: string): Inbox {
    return {
        id,
        jira_key: key,
        summary,
        jira_status: status,
        assignee: 'Adam Feiss',
        url: `https://example.atlassian.net/browse/${key}`,
        inbox_state: 'pending',
        description: `${summary}\n\nAkzeptanzkriterien siehe Ticket.`,
    };
}

function assistant(text: string, tool?: [string, unknown]): Omit<RunEvent, 'id' | 'seq' | 'created_at'> {
    const content: unknown[] = [];
    if (text) content.push({ type: 'text', text });
    if (tool) content.push({ type: 'tool_use', name: tool[0], input: tool[1] });
    return { kind: 'assistant', payload: { message: { content } } };
}

function run(id: number, ticket: Inbox | null, over: Partial<Run>): Run {
    return {
        id,
        ticket_id: ticket?.id ?? null,
        ticket,
        prompt: ticket ? `Jira ticket ${ticket.jira_key}: ${ticket.summary}` : 'Free form task',
        state: 'running',
        desired_state: 'run',
        stalled: false,
        session_id: null,
        triage: { repo: 'invoicehub', kind: 'implement', app: 'invoicehub', plan: 'Add the field to the list query, then show it in the table.' },
        worktree_path: `/home/me/jar-work/${ticket?.jira_key ?? id}/invoicehub`,
        branch: ticket ? `feature/${ticket.jira_key}-mock` : null,
        container_name: ticket ? `jar-${ticket.jira_key.toLowerCase()}-invoicehub` : null,
        db_name: null,
        input_tokens: 41200,
        output_tokens: 6800,
        cost_usd: 0.31,
        error: null,
        started_at: minutes(20),
        last_event_at: minutes(0),
        finished_at: null,
        result: null,
        existing: null,
        ...over,
    };
}

function events(items: Omit<RunEvent, 'id' | 'seq' | 'created_at'>[], base: number): RunEvent[] {
    return items.map((e, i) => ({ ...e, id: base + i, seq: i + 1, created_at: minutes(items.length - i) }));
}

const COMMON_EVENTS = [
    { kind: 'runner.progress', payload: { text: 'Triage: repo invoicehub, kind implement' } },
    assistant('I will start by reading the list controller.', ['Read', { file_path: 'app/Http/Controllers/DocumentController.php' }]),
    assistant('The query selects only the title. I add the description column.', ['Edit', { file_path: 'app/Models/Document.php' }]),
    assistant('Now the table component.'),
];

export function createState(): State {
    const tickets: Inbox[] = [];
    for (let i = 0; i < 24; i++) {
        tickets.push(makeTicket(i + 1, `AUGDEV-${2300 - i}`, SUMMARIES[i % SUMMARIES.length], STATUSES[i % STATUSES.length]));
    }
    const t = (n: number) => tickets[n];
    t(0).inbox_state = t(1).inbox_state = t(2).inbox_state = t(3).inbox_state = t(4).inbox_state = t(5).inbox_state = t(6).inbox_state = 'approved';

    const bashPermission = (id: number, command: string): InputRequest => ({
        id,
        kind: 'permission',
        question: `Allow Bash? ${JSON.stringify({ command })}`,
        options: ['allow', 'allow_always', 'deny'],
        answer: null,
    });

    const runs: RunData[] = [
        {
            run: run(1, t(0), { state: 'waiting_input' }),
            tasks: [
                { id: 1, title: 'Read the list controller', status: 'done' },
                { id: 2, title: 'Add the description column', status: 'in_progress' },
                { id: 3, title: 'Update the table component', status: 'pending' },
            ],
            events: events(COMMON_EVENTS, 100),
            inputs: [
                bashPermission(1, 'git status --short'),
                bashPermission(2, 'docker exec jar-augdev-2300-invoicehub php artisan test --filter=DocumentTest'),
                { id: 3, kind: 'question', question: 'Should the description be truncated to 120 characters?', options: ['Yes', 'No'], answer: null },
            ],
            diff_stat: ' app/Models/Document.php | 4 +++-\n 1 file changed, 3 insertions(+), 1 deletion(-)',
        },
        {
            run: run(2, t(1), { state: 'running', existing: { branch: 'feature/AUGDEV-2299-old', mr: { iid: 274, title: 'Duplicates', state: 'opened', web_url: 'https://gitlab.example/mr/274', source_branch: 'feature/AUGDEV-2299-old' } } }),
            tasks: [{ id: 4, title: 'Address review comments', status: 'in_progress' }],
            events: events(COMMON_EVENTS, 200),
            inputs: [],
            diff_stat: null,
        },
        { run: run(3, t(2), { state: 'running', stalled: true, last_event_at: minutes(12) }), tasks: [], events: events(COMMON_EVENTS.slice(0, 2), 300), inputs: [], diff_stat: null },
        { run: run(4, t(3), { state: 'paused', desired_state: 'pause' }), tasks: [], events: events(COMMON_EVENTS.slice(0, 3), 400), inputs: [], diff_stat: null },
        {
            run: run(5, t(4), { state: 'failed', error: 'claude exited with status 1: Credit balance is too low', finished_at: minutes(5) }),
            tasks: [],
            events: events(COMMON_EVENTS.slice(0, 2), 500),
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(6, t(5), {
                state: 'completed',
                cost_usd: 0.28,
                finished_at: minutes(60),
                triage: { repo: 'infohub', kind: 'explore', app: null, plan: 'Find out why search is slow.' },
                result: { summary_md: 'Search is slow because of a missing index.', findings_md: '## Findings\n- Missing index on documents.title' },
            }),
            tasks: [{ id: 6, title: 'Profile the query', status: 'done' }],
            events: events([...COMMON_EVENTS, { kind: 'result.success', payload: { result: 'Done. The findings are posted to the ticket.' } }], 600),
            inputs: [{ ...bashPermission(10, 'ls'), answer: 'allow' }],
            diff_stat: null,
        },
        { run: run(7, t(6), { state: 'cancelled', finished_at: minutes(90) }), tasks: [], events: [], inputs: [], diff_stat: null },
        { run: run(8, null, { state: 'approved', started_at: null, triage: null, worktree_path: null, branch: null, container_name: null, cost_usd: 0, input_tokens: 0, output_tokens: 0 }), tasks: [], events: [], inputs: [], diff_stat: null },
    ];

    const logs: LogLine[] = [
        { ts: ago(30), source: 'jar', text: 'Starting. Press Ctrl+C to stop everything.' },
        { ts: ago(30), source: 'web', text: 'Server running at `http://127.0.0.1:8000`.' },
        { ts: ago(29), source: 'schedule', text: 'poll-jira: 24 tickets, 3 new' },
        { ts: ago(20), source: 'agents', text: 'run 1 preparing' },
        { ts: ago(19), source: 'agents', text: 'run 1 running' },
        { ts: ago(12), source: 'agents', text: 'run 3 stalled: no output for 12 minutes' },
        { ts: ago(5), source: 'agents', text: 'run 5 failed: claude exited with status 1' },
        { ts: ago(1), source: 'schedule', text: 'poll-jira ERROR: 401 Unauthorized' },
    ];

    return {
        nextId: 100,
        tickets,
        runs,
        logs,
        settings: {
            jql: 'project = AUGDEV AND assignee = currentUser() AND statusCategory != Done',
            max_concurrent: 2,
            stall_minutes: 5,
            transition_start: 'In Arbeit',
            transition_review: 'Review',
            skip_start_statuses: 'Review',
            allowed_tools: 'Read,Grep,Glob,Edit,Write,Bash(git:*)',
        },
    };
}
