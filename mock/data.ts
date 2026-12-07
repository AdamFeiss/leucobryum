// In-memory mock state for the UI dev server. Shapes mirror what the Rust handlers send.
import type { InputRequest, Run, RunEvent, RunTask, Ticket, WorkflowStep } from '../resources/js/types';

export interface LogLine {
    ts: number;
    source: string;
    level: 'trace' | 'debug' | 'info' | 'warn' | 'error';
    target: string;
    text: string;
}

export interface Inbox extends Ticket {
    inbox_state: 'pending' | 'approved' | 'dismissed' | 'closed';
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
    skills: Record<string, string>;
    tickets: Inbox[];
    runs: RunData[];
    logs: LogLine[];
    settings: Record<string, string | number | boolean>;
    connectors: Record<
        string,
        { enabled: boolean; config: Record<string, string>; token_set: boolean; workflow: WorkflowStep[] }
    >;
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

type Raw = Omit<RunEvent, 'id' | 'seq' | 'created_at'>;

let toolCounter = 0;
function assistant(text: string, tool?: [string, unknown]): Raw {
    const content: unknown[] = [];
    if (text) {
        content.push({ type: 'text', text });
    }
    if (tool) {
        content.push({ type: 'tool_use', id: `toolu_${++toolCounter}`, name: tool[0], input: tool[1] });
    }
    return { kind: 'assistant', payload: { message: { content } } };
}
const thinking = (text: string): Raw => ({
    kind: 'assistant',
    payload: { message: { content: [{ type: 'thinking', thinking: text }] } },
});
/** The result for the most recent tool call. */
const toolResult = (text: string, isError = false): Raw => ({
    kind: 'user',
    payload: {
        message: {
            content: [
                {
                    type: 'tool_result',
                    tool_use_id: `toolu_${toolCounter}`,
                    content: [{ type: 'text', text }],
                    is_error: isError,
                },
            ],
        },
    },
});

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
        flags: null,
        triage: {
            repo: 'invoicehub',
            kind: 'implement',
            app: 'invoicehub',
            plan: 'Add the field to the list query, then show it in the table.',
        },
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

const COMMON_EVENTS: Raw[] = [
    { kind: 'runner.progress', payload: { text: 'Triage: repo invoicehub, kind implement' } },
    thinking(
        'The ticket wants the description in the list. I should check the query first and whether the field is hidden.',
    ),
    assistant('I will start by reading the list controller.', [
        'Read',
        { file_path: 'app/Http/Controllers/DocumentController.php' },
    ]),
    toolResult(
        '<?php\n\nclass DocumentController extends Controller\n{\n    public function index() { return Document::query()->select(["id", "title"])->paginate(); }\n}',
    ),
    assistant('The query selects only the title. I add the description column.', [
        'Edit',
        {
            file_path: 'app/Http/Controllers/DocumentController.php',
            old_string: '->select(["id", "title"])',
            new_string: '->select(["id", "title", "description"])',
        },
    ]),
    toolResult('The file has been updated.'),
    assistant('Let me run the tests.', [
        'Bash',
        {
            command: 'docker exec jar-augdev-2300-invoicehub php artisan test --filter=DocumentTest',
            description: 'Run the document tests',
        },
    ]),
    toolResult('FAIL  Tests\\Feature\\DocumentTest\n  x it lists the description\n\nTests:  1 failed, 4 passed', true),
    assistant(
        "One test fails because the factory has no description. Next I fix the factory.\n\n```php\n'description' => fake()->sentence(),\n```",
    ),
];

// Mirrors `connectors::catalog()` of the Rust server.
export const catalog = {
    events: [
        { id: 'run.started', label: 'A run starts working' },
        { id: 'run.completed', label: 'A run completes' },
    ],
    kinds: {
        jira: {
            label: 'Jira',
            config: [
                { key: 'base_url', label: 'Address', placeholder: 'https://example.atlassian.net' },
                { key: 'email', label: 'Account email', placeholder: 'me@example.com' },
                { key: 'jql', label: 'Tickets to poll (JQL)', wide: true },
                { key: 'transition_via', label: 'Statuses a ticket may pass through', wide: true },
            ],
            token_label: 'API token',
            actions: [
                {
                    id: 'jira.transition',
                    label: 'Move the ticket to a status',
                    params: [
                        { key: 'to', label: 'Status' },
                        { key: 'skip_if_in', label: 'Leave the ticket alone when it is in', placeholder: 'Review' },
                        { key: 'skip_unless_commits', label: 'Skip an implement run without commits', type: 'bool' },
                    ],
                },
                {
                    id: 'jira.comment_findings',
                    label: 'Comment the findings on the ticket',
                    params: [{ key: 'kinds', label: 'Run kinds', placeholder: 'explore' }],
                },
            ],
        },
        gitlab: {
            label: 'GitLab',
            config: [{ key: 'host', label: 'Host (empty: from the repository)', placeholder: 'gitlab.example.com' }],
            token_label: 'Access token',
            actions: [
                { id: 'gitlab.open_merge_request', label: 'Push the branch and open a merge request', params: [] },
            ],
        },
    },
};

export const presetWorkflow = (kind: string): WorkflowStep[] =>
    kind === 'jira'
        ? [
              {
                  id: 'start',
                  event: 'run.started',
                  action: 'jira.transition',
                  enabled: true,
                  params: { to: 'In Arbeit', skip_if_in: 'Review' },
              },
              {
                  id: 'findings',
                  event: 'run.completed',
                  action: 'jira.comment_findings',
                  enabled: true,
                  params: { kinds: 'explore' },
              },
              {
                  id: 'review',
                  event: 'run.completed',
                  action: 'jira.transition',
                  enabled: true,
                  params: { to: 'Review', skip_unless_commits: true },
              },
          ]
        : [
              {
                  id: 'merge-request',
                  event: 'run.completed',
                  action: 'gitlab.open_merge_request',
                  enabled: false,
                  params: {},
              },
          ];

export const presetConfig = (kind: string): Record<string, string> =>
    kind === 'jira'
        ? {
              base_url: '',
              email: '',
              jql: 'assignee = currentUser() AND statusCategory != Done AND issuetype != Epic ORDER BY updated DESC',
              transition_via: 'Ready for Development,In Arbeit',
          }
        : { host: '' };

export function createState(): State {
    const tickets: Inbox[] = [];
    for (let i = 0; i < 24; i++) {
        tickets.push(
            makeTicket(i + 1, `AUGDEV-${2300 - i}`, SUMMARIES[i % SUMMARIES.length], STATUSES[i % STATUSES.length]),
        );
    }
    const t = (n: number) => tickets[n];
    t(0).inbox_state =
        t(1).inbox_state =
        t(2).inbox_state =
        t(3).inbox_state =
        t(4).inbox_state =
        t(5).inbox_state =
        t(6).inbox_state =
            'approved';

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
                bashPermission(
                    2,
                    'docker exec jar-augdev-2300-invoicehub sh -c "cd /opt/invoicehub-app && php artisan test --filter=DocumentTest --stop-on-failure --coverage-html /tmp/coverage-report-for-the-document-tests && cat /tmp/coverage-report-for-the-document-tests/index.html | head -n 200"',
                ),
                {
                    id: 3,
                    kind: 'question',
                    question: 'Should the description be truncated to 120 characters?',
                    options: ['Yes', 'No'],
                    answer: null,
                },
            ],
            diff_stat: ' app/Models/Document.php | 4 +++-\n 1 file changed, 3 insertions(+), 1 deletion(-)',
        },
        {
            run: run(2, t(1), {
                state: 'running',
                existing: {
                    branch: 'feature/AUGDEV-2299-old',
                    mr: {
                        iid: 274,
                        title: 'Duplicates',
                        state: 'opened',
                        web_url: 'https://gitlab.example/mr/274',
                        source_branch: 'feature/AUGDEV-2299-old',
                    },
                },
            }),
            tasks: [{ id: 4, title: 'Address review comments', status: 'in_progress' }],
            events: events(COMMON_EVENTS, 200),
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(3, t(2), { state: 'running', stalled: true, last_event_at: minutes(12) }),
            tasks: [],
            events: events(COMMON_EVENTS.slice(0, 4), 300),
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(4, t(3), { state: 'paused', desired_state: 'pause' }),
            tasks: [],
            events: events(COMMON_EVENTS.slice(0, 5), 400),
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(5, t(4), {
                existing: { branch: 'feature/AUGDEV-2299_Pushed', pushed_at: minutes(20), mr: null },
                state: 'failed',
                error: 'claude exited with status 1: Credit balance is too low',
                finished_at: minutes(5),
            }),
            tasks: [],
            events: events(COMMON_EVENTS.slice(0, 4), 500),
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(6, t(5), {
                state: 'completed',
                cost_usd: 0.28,
                finished_at: minutes(60),
                triage: { repo: 'infohub', kind: 'explore', app: null, plan: 'Find out why search is slow.' },
                existing: {
                    branch: 'feature/AUGDEV-2295_Search',
                    pushed_at: minutes(30),
                    mr: {
                        iid: 281,
                        title: 'Search index',
                        state: 'merged',
                        web_url: 'https://gitlab.example/mr/281',
                        source_branch: 'feature/AUGDEV-2295_Search',
                    },
                },
                result: {
                    summary_md: 'Search is slow because of a missing index.',
                    findings_md: '## Findings\n- Missing index on documents.title',
                },
            }),
            tasks: [{ id: 6, title: 'Profile the query', status: 'done' }],
            events: events(
                [
                    ...COMMON_EVENTS,
                    { kind: 'result.success', payload: { result: 'Done. The findings are posted to the ticket.' } },
                ],
                600,
            ),
            inputs: [{ ...bashPermission(10, 'ls'), answer: 'allow' }],
            diff_stat: null,
        },
        {
            run: run(9, t(7), {
                state: 'waiting_input',
                triage: { repo: 'invoicehub', kind: 'implement', app: 'invoicehub', plan: 'Check the export.' },
            }),
            tasks: [],
            events: events(COMMON_EVENTS.slice(0, 4), 700),
            inputs: [
                {
                    id: 20,
                    kind: 'question',
                    question:
                        'The agent finished, but it made no commit.\n\nWhat the agent reported:\n\nThe export already handles umlauts: `ExportService` writes UTF-8 with a BOM.\n\nTell it what to do next, or close the run.',
                    options: ['Nothing to change. Close the run.'],
                    answer: null,
                },
            ],
            diff_stat: null,
        },
        {
            run: run(7, t(6), { state: 'cancelled', finished_at: minutes(90) }),
            tasks: [],
            events: [],
            inputs: [],
            diff_stat: null,
        },
        {
            run: run(8, null, {
                state: 'approved',
                started_at: null,
                triage: null,
                worktree_path: null,
                branch: null,
                container_name: null,
                cost_usd: 0,
                input_tokens: 0,
                output_tokens: 0,
            }),
            tasks: [],
            events: [],
            inputs: [],
            diff_stat: null,
        },
    ];

    const log = (m: number, source: string, level: LogLine['level'], target: string, text: string): LogLine => ({
        ts: ago(m),
        source,
        level,
        target,
        text,
    });
    const logs: LogLine[] = [
        log(30, 'jar', 'info', '', 'started (pid 4242)'),
        log(30, 'web', 'info', '', 'Server running at `http://127.0.0.1:8000`.'),
        log(
            29,
            'schedule',
            'debug',
            'app::jira::sync',
            'Polling Jira jql=project = AUGDEV AND assignee = currentUser()',
        ),
        log(29, 'schedule', 'info', 'app::jira::sync', 'Jira poll done fetched=24 new=3'),
        log(28, 'web', 'debug', 'laravel::request', 'GET / 200 52.2ms status=200'),
        log(21, 'agents', 'info', 'app::agents::supervisor', 'Starting run run=1 state=Approved'),
        log(
            21,
            'agents',
            'info',
            'app::agents::workspace',
            'Preparing the workspace ticket=AUGDEV-2300 repo=invoicehub app=invoicehub',
        ),
        log(
            21,
            'agents',
            'debug',
            'app::agents::workspace',
            'Ran command program=git args=worktree add /home/me/jar-work/AUGDEV-2300/invoicehub ok=true ms=212',
        ),
        log(20, 'agents', 'info', 'app::agents::supervisor', 'Agent process started run=1 pid=51234 resume=false'),
        log(20, 'agents', 'debug', 'app::agents::supervisor', 'Agent event run=1 kind=assistant'),
        log(19, 'agents', 'info', 'app::http::handlers::mcp', 'Agent asks for permission run=1 tool=Bash request=1'),
        log(12, 'agents', 'warn', 'app::agents::supervisor', 'Run is silent; marked as stalled run=3 minutes=5'),
        log(9, 'web', 'warn', 'laravel::request', 'GET /nope 404 4.7ms status=404'),
        log(
            5,
            'agents',
            'error',
            'app::agents::supervisor',
            'Run failed run=5 error=claude exited with status 1: Credit balance is too low',
        ),
        log(
            3,
            'schedule',
            'warn',
            'app::jira::write',
            'Jira offers no such transition ticket=AUGDEV-2285 target=Review',
        ),
        log(1, 'schedule', 'error', 'app::jira::sync', 'Jira poll failed error=401 Unauthorized'),
        log(0, 'agents', 'debug', 'app::agents::supervisor', 'Concurrency cap reached; run waits run=8 cap=2'),
    ];

    return {
        nextId: 100,
        skills: {
            'technical-writing-style':
                '---\nname: technical-writing-style\ndescription: Apply simplified technical writing rules to documentation.\n---\n\n# Technical writing\n\nUse short sentences.\n',
            caveman:
                '---\nname: caveman\ndescription: >\n  Ultra-compressed communication mode.\n---\n\nRespond terse.\n',
        },
        tickets,
        runs,
        logs,
        connectors: {},
        settings: {
            max_concurrent: 2,
            stall_minutes: 5,
            allowed_tools: 'Read,Grep,Glob,Edit,Write,Bash(git:*)',
            yolo: false,
        },
    };
}
