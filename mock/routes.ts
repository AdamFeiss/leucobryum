// Mock versions of the Rust handlers: same URLs, same props, state kept in memory.
import { catalog, createState, makeTicket, presetConfig, presetWorkflow, type RunData, type State } from './data';

export let state: State = createState();
export const reset = () => (state = createState());

export interface Reply {
    component?: string;
    props?: Record<string, unknown>;
    /** Redirect target for a POST. */
    redirect?: string;
    errors?: Record<string, string>;
    notFound?: boolean;
    json?: unknown;
}

const lower = (v: unknown) => String(v ?? '').toLowerCase();
const clean = (v: unknown) => (typeof v === 'string' && v.trim() ? v.trim() : null);
const description = (content: string) => /^description:\s*>?\s*\n?\s*(.+)$/m.exec(content)?.[1]?.trim() ?? '';
const matches = (fields: unknown[], q: string | null) =>
    !q ||
    q
        .toLowerCase()
        .split(/\s+/)
        .every((term) => fields.some((f) => lower(f).includes(term)));

const ACTIVE = ['triaging', 'preparing', 'running', 'finalizing'];
const TERMINAL = ['completed', 'failed', 'cancelled'];
const FILTERS: Record<string, (r: RunData['run']) => boolean> = {
    attention: (r) => r.state === 'waiting_input' || (r.stalled && !TERMINAL.includes(r.state)),
    active: (r) => ACTIVE.includes(r.state),
    queued: (r) => r.state === 'approved',
    paused: (r) => r.state === 'paused',
    failed: (r) => r.state === 'failed',
    completed: (r) => r.state === 'completed',
    cancelled: (r) => r.state === 'cancelled',
};

const find = (id: string) => state.runs.find((r) => String(r.run.id) === id);

const history = { cpu: 30, mem: 52, cores: Array.from({ length: 8 }, () => 20 + Math.random() * 40) };
const wiggle = (value: number, step: number) => Math.min(99, Math.max(2, value + (Math.random() - 0.5) * step));

function monitor() {
    history.cpu = wiggle(history.cpu, 25);
    history.mem = wiggle(history.mem, 3);
    history.cores = history.cores.map((c) => wiggle(c, 40));
    const proc = (pid: number, name: string, kind: string, run_id: number | null, cpu: number, mem_mb: number) => ({
        pid,
        name,
        cmd: name,
        kind,
        run_id,
        cpu: +(cpu * Math.random()).toFixed(1),
        mem_mb,
        threads: 8,
    });
    return {
        cpu: history.cpu,
        cores: history.cores,
        memory: {
            total_mb: 32768,
            used_mb: Math.round((history.mem / 100) * 32768),
            swap_total_mb: 8192,
            swap_used_mb: 1024,
        },
        load: [1.2, 0.9, 0.7],
        uptime_seconds: 3 * 86400 + 4 * 3600,
        processes: [
            proc(1201, 'agents', 'runner', null, 3, 48),
            proc(1202, 'schedule', 'runner', null, 1, 41),
            proc(1203, 'web', 'runner', null, 4, 62),
            proc(51234, 'claude', 'agent', 1, 40, 412),
            proc(51301, 'php', 'agent', 1, 25, 96),
            proc(51877, 'claude', 'agent', 2, 35, 380),
            proc(2210, 'code', 'system', null, 30, 910),
            proc(1980, 'firefox', 'system', null, 28, 1630),
            proc(3011, 'postgres', 'system', null, 6, 210),
        ].sort((a, b) => (a.kind === 'system' ? 1 : 0) - (b.kind === 'system' ? 1 : 0) || b.cpu - a.cpu),
    };
}

export function get(path: string, query: URLSearchParams): Reply {
    if (path === '/api/monitor') {
        return { json: monitor() };
    }
    if (path === '/') {
        const q = clean(query.get('q'));
        const stateFilter = query.get('state') && FILTERS[query.get('state')!] ? query.get('state')! : null;
        const sorted = [...state.runs].map((r) => r.run).sort((a, b) => b.id - a.id);
        const byText = sorted.filter((r) => matches([r.ticket?.jira_key, r.ticket?.summary, r.prompt, r.branch], q));
        const counts = Object.fromEntries(Object.entries(FILTERS).map(([name, f]) => [name, byText.filter(f).length]));
        const runs = byText.filter((r) => !stateFilter || FILTERS[stateFilter](r));
        const pending = state.tickets.filter((t) => t.inbox_state === 'pending').length;
        return {
            component: 'Dashboard',
            props: { runs, pending, filters: { q, state: stateFilter }, counts, total: byText.length },
        };
    }
    if (path === '/inbox') {
        const q = clean(query.get('q'));
        const status = clean(query.get('status'));
        const all = state.tickets.filter((t) => t.inbox_state === 'pending');
        const statuses = [...new Set(all.map((t) => t.jira_status))].sort();
        const tickets = all
            .filter((t) => !status || t.jira_status === status)
            .filter((t) => matches([t.jira_key, t.summary, t.description, t.assignee], q));
        return { component: 'Inbox', props: { tickets, filters: { q, status }, statuses, total: all.length } };
    }
    if (path === '/runs/new') {
        const ticket = state.tickets.find((t) => String(t.id) === query.get('ticket') && t.inbox_state === 'pending');
        return { component: 'Runs/New', props: { ticket: ticket ?? null } };
    }
    if (path === '/logs') {
        const q = clean(query.get('q'));
        const source = clean(query.get('source'));
        const LEVELS = ['trace', 'debug', 'info', 'warn', 'error'];
        const level = LEVELS.includes(query.get('level') ?? '') ? query.get('level')! : 'info';
        const sources = [...new Set(state.logs.map((l) => l.source))].sort();
        const counts = Object.fromEntries(
            LEVELS.map((name) => [name, state.logs.filter((l) => l.level === name).length]),
        );
        const lines = state.logs
            .filter((l) => LEVELS.indexOf(l.level) >= LEVELS.indexOf(level))
            .filter((l) => (!source || l.source === source) && matches([l.text, l.target], q))
            .slice(-500);
        return { component: 'Logs', props: { lines, sources, counts, filters: { q, source, level } } };
    }
    if (path === '/skills') {
        const skills = Object.entries(state.skills)
            .sort(([a], [b]) => a.localeCompare(b))
            .map(([name, content]) => ({ name, description: description(content), files: 0 }));
        return { component: 'Skills', props: { skills, dir: '/home/me/.claude/skills' } };
    }
    const sk = /^\/skills\/([a-z0-9-]+)$/.exec(path);
    if (sk && state.skills[sk[1]] !== undefined) {
        const skill = { name: sk[1], content: state.skills[sk[1]], files: [] };
        return { component: 'Skills/Edit', props: { skill, dir: '/home/me/.claude/skills' } };
    }
    if (path === '/connectors') {
        const connectors = Object.entries(catalog.kinds).map(([kind, def]) => ({
            kind,
            label: def.label,
            connector: state.connectors[kind] ? { kind, ...state.connectors[kind] } : null,
        }));
        return {
            component: 'Connectors',
            props: {
                catalog,
                connectors,
                detected: {
                    jira: {
                        source: 'environment (JIRA_*)',
                        summary: 'https://example.atlassian.net as me@example.com',
                    },
                    gitlab: { source: 'glab login', summary: 'Logged in to gitlab.example.com as me' },
                },
                confirm: 'confirm',
            },
        };
    }
    if (path === '/gallery') {
        return { component: 'Gallery', props: {} };
    }
    if (path === '/settings') {
        return { component: 'Settings', props: { settings: state.settings } };
    }
    const m = /^\/runs\/(\d+)$/.exec(path);
    if (m) {
        const data = find(m[1]);
        if (!data) {
            return { notFound: true };
        }
        return {
            component: 'Runs/Show',
            props: {
                run: data.run,
                ticket: data.run.ticket ?? null,
                tasks: data.tasks,
                events: data.events,
                inputs: data.inputs,
                diff_stat: data.diff_stat,
            },
        };
    }
    return { notFound: true };
}

export function post(path: string, body: Record<string, any>, back: string): Reply {
    let m: RegExpExecArray | null;
    if (path === '/inbox/sync') {
        const n = state.nextId++;
        state.tickets.unshift(makeTicket(n, `AUGDEV-${2400 + n}`, 'Freshly synced ticket', 'To Do'));
        return { redirect: back };
    }
    if (path === '/inbox/dismiss' || path === '/inbox/start' || path === '/inbox/done' || path === '/inbox/wont-do') {
        const ids: number[] = body.ids ?? [];
        const picked = state.tickets.filter((t) => ids.includes(t.id) && t.inbox_state === 'pending');
        if (path === '/inbox/dismiss') {
            picked.forEach((t) => (t.inbox_state = 'dismissed'));
        } else if (path === '/inbox/done' || path === '/inbox/wont-do') {
            for (const ticket of picked) {
                const data = runFor(state.nextId++, ticket);
                Object.assign(data.run, {
                    state: 'completed',
                    prompt: `Move ${ticket.jira_key} to the closing status.`,
                });
                state.runs.push(data);
                ticket.inbox_state = 'approved';
            }
        } else {
            const groups = body.combined && picked.length > 1 ? [picked] : picked.map((t) => [t]);
            for (const group of groups) {
                const id = state.nextId++;
                state.runs.push(runFor(id, group[0]));
                group.forEach((t) => (t.inbox_state = 'approved'));
            }
        }
        return { redirect: back };
    }
    if ((m = /^\/inbox\/(\d+)\/(done|wont-do)$/.exec(path))) {
        const ticket = state.tickets.find((t) => String(t.id) === m![1]);
        if (!ticket) {
            return { notFound: true };
        }
        const id = state.nextId++;
        const data = runFor(id, ticket);
        Object.assign(data.run, { state: 'completed', prompt: `Move ${ticket.jira_key} to the closing status.` });
        state.runs.push(data);
        ticket.inbox_state = 'approved';
        return { redirect: `/runs/${id}` };
    }
    if ((m = /^\/inbox\/(\d+)\/(approve|dismiss)$/.exec(path))) {
        const ticket = state.tickets.find((t) => String(t.id) === m![1]);
        if (!ticket) {
            return { notFound: true };
        }
        ticket.inbox_state = m[2] === 'approve' ? 'approved' : 'dismissed';
        if (m[2] === 'approve') {
            const id = state.nextId++;
            state.runs.push(runFor(id, ticket));
        }
        return { redirect: back };
    }
    if (path === '/skills') {
        const name = String(body.name ?? '')
            .trim()
            .toLowerCase();
        if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(name)) {
            return {
                redirect: back,
                errors: { name: 'Use lowercase letters, digits and `-` (at most 64 characters).' },
            };
        }
        if (state.skills[name] !== undefined) {
            return { redirect: back, errors: { name: `A skill named \`${name}\` exists already.` } };
        }
        state.skills[name] = `---\nname: ${name}\ndescription: ${body.description}\n---\n\n# ${name}\n`;
        return { redirect: `/skills/${name}` };
    }
    if ((m = /^\/skills\/([a-z0-9-]+)(\/delete)?$/.exec(path)) && state.skills[m[1]] !== undefined) {
        if (m[2]) {
            delete state.skills[m[1]];
            return { redirect: '/skills' };
        }
        const content = String(body.content ?? '');
        if (!/^---\n[\s\S]*\bname:[\s\S]*\bdescription:[\s\S]*\n---/.test(content)) {
            return {
                redirect: back,
                errors: { content: 'The file must start with front matter that has name and description.' },
            };
        }
        state.skills[m[1]] = content;
        return { redirect: back };
    }
    if (path === '/runs') {
        if (!clean(body.prompt)) {
            return { redirect: back, errors: { prompt: 'The prompt field is required.' } };
        }
        const id = state.nextId++;
        const ticket = state.tickets.find((t) => t.id === body.ticket_id && t.inbox_state === 'pending') ?? null;
        const data = runFor(id, ticket);
        data.run.flags = clean(body.flags);
        data.run.prompt = ticket ? `${ticket.summary}\n\nAdditional instructions:\n${body.prompt}` : body.prompt;
        if (ticket) {
            ticket.inbox_state = 'approved';
        }
        state.runs.push(data);
        return { redirect: `/runs/${id}` };
    }
    if ((m = /^\/runs\/(\d+)\/message$/.exec(path))) {
        const data = find(m[1]);
        if (!data) {
            return { notFound: true };
        }
        if (!clean(body.text)) {
            return { redirect: back, errors: { text: 'The text field is required.' } };
        }
        data.inputs.push({
            id: state.nextId++,
            kind: 'question',
            question: 'Message from the user to the finished run.',
            options: null,
            answer: String(body.text),
        });
        Object.assign(data.run, { state: 'approved', desired_state: 'run', error: null, finished_at: null });
        return { redirect: back };
    }
    if ((m = /^\/runs\/(\d+)\/update$/.exec(path))) {
        const data = find(m[1]);
        if (!data) {
            return { notFound: true };
        }
        if (!clean(body.prompt)) {
            return { redirect: back, errors: { prompt: 'The prompt field is required.' } };
        }
        const repo = clean(body.repo);
        data.run.prompt = String(body.prompt);
        data.run.flags = clean(body.flags);
        data.run.triage = repo
            ? { repo, kind: String(body.kind ?? 'implement'), app: clean(body.app) || null, plan: '' }
            : null;
        if (body.restart) {
            Object.assign(data.run, { state: 'approved', desired_state: 'run', error: null });
        }
        return { redirect: back };
    }
    if ((m = /^\/runs\/(\d+)\/delete$/.exec(path))) {
        state.runs = state.runs.filter((d) => String(d.run.id) !== m![1]);
        return { redirect: '/' };
    }
    if ((m = /^\/runs\/(\d+)\/(pause|resume|cancel|retry|push|editor)$/.exec(path))) {
        const data = find(m[1]);
        if (!data) {
            return { notFound: true };
        }
        const r = data.run;
        if (m[2] === 'pause' && !TERMINAL.includes(r.state)) {
            Object.assign(r, { state: 'paused', desired_state: 'pause' });
        }
        if (m[2] === 'resume' && r.state === 'paused') {
            Object.assign(r, { state: 'running', desired_state: 'run' });
        }
        if (m[2] === 'cancel' && !TERMINAL.includes(r.state)) {
            Object.assign(r, { state: 'cancelled', desired_state: 'cancel', finished_at: new Date().toISOString() });
        }
        if (m[2] === 'retry' && r.state === 'failed') {
            Object.assign(r, { state: 'approved', desired_state: 'run', error: null });
        }
        if (m[2] === 'editor') {
            pushNote(data, 'workspace', `Opened /home/me/gitlab/invoicehub on \`${r.branch}\` in the editor.`);
        }
        if (m[2] === 'push') {
            pushNote(data, 'push', 'Pushed. MR: https://gitlab.example/mr/999');
        }
        return { redirect: back };
    }
    if ((m = /^\/runs\/(\d+)\/permissions\/answer$/.exec(path))) {
        const data = find(m[1]);
        if (!data) {
            return { notFound: true };
        }
        data.inputs
            .filter((i) => i.kind === 'permission' && i.answer === null)
            .forEach((i) => (i.answer = String(body.answer)));
        if (data.run.state === 'waiting_input' && !data.inputs.some((i) => i.answer === null)) {
            data.run.state = 'running';
        }
        return { redirect: back };
    }
    if ((m = /^\/runs\/(\d+)\/inputs\/(\d+)\/answer$/.exec(path))) {
        const data = find(m[1]);
        const input = data?.inputs.find((i) => String(i.id) === m![2]);
        if (!data || !input) {
            return { notFound: true };
        }
        input.answer ??= String(body.answer ?? '');
        if (input.answer === 'allow_always') {
            const tool = /^Allow (\S+?)\? /.exec(input.question)?.[1];
            data.inputs
                .filter((i) => i.answer === null && tool && i.question.startsWith(`Allow ${tool}? `))
                .forEach((i) => (i.answer = 'allow'));
        }
        // Back to running once nothing is open any more, like the real server.
        if (data.run.state === 'waiting_input' && !data.inputs.some((i) => i.answer === null)) {
            data.run.state = 'running';
        }
        return { redirect: back };
    }
    if ((m = /^\/connectors\/(jira|gitlab)(?:\/(settings|token|workflow|workflow\/reset|remove))?$/.exec(path))) {
        const [, kind, action] = m;
        const c = state.connectors[kind];
        if (!action) {
            state.connectors[kind] ??= {
                enabled: true,
                config: presetConfig(kind),
                token_set: false,
                workflow: presetWorkflow(kind),
            };
            return { redirect: back };
        }
        if (!c) {
            return { notFound: true };
        }
        if (action === 'remove') {
            delete state.connectors[kind];
        }
        if (action === 'settings') {
            Object.assign(c, { enabled: Boolean(body.enabled), config: { ...c.config, ...body.config } });
        }
        if (action === 'workflow/reset') {
            c.workflow = presetWorkflow(kind);
        }
        if (action === 'workflow') {
            c.workflow = body.steps;
        }
        if (action === 'token') {
            if (body.confirm !== 'confirm') {
                return { redirect: back, errors: { confirm: 'Type "confirm" to confirm.' } };
            }
            c.token_set = true;
        }
        return { redirect: back };
    }
    if (path === '/settings') {
        const errors: Record<string, string> = {};
        if (!clean(body.jql)) {
            errors.jql = 'The jql field is required.';
        }
        if (!(Number(body.max_concurrent) >= 1)) {
            errors.max_concurrent = 'The max concurrent field must be at least 1.';
        }
        if (Object.keys(errors).length) {
            return { redirect: back, errors };
        }
        Object.assign(state.settings, body);
        return { redirect: back };
    }
    return { notFound: true };
}

function runFor(id: number, ticket: ReturnType<typeof makeTicket> | null): RunData {
    return {
        run: {
            id,
            ticket_id: ticket?.id ?? null,
            ticket,
            prompt: ticket ? `Jira ticket ${ticket.jira_key}: ${ticket.summary}` : '',
            flags: null,
            state: 'approved',
            desired_state: 'run',
            stalled: false,
            session_id: null,
            triage: null,
            worktree_path: null,
            branch: null,
            container_name: null,
            db_name: null,
            input_tokens: 0,
            output_tokens: 0,
            cost_usd: 0,
            error: null,
            started_at: null,
            last_event_at: null,
            finished_at: null,
            result: null,
            existing: null,
        },
        tasks: [],
        events: [],
        inputs: [],
        diff_stat: null,
    };
}

function pushNote(data: RunData, kind: string, text: string) {
    data.events.push({
        id: Date.now(),
        seq: data.events.length + 1,
        kind: `runner.${kind}`,
        payload: { text },
        created_at: new Date().toISOString(),
    });
}

/** Makes the UI look alive: running runs produce events, the log grows, queued runs start. */
export function tick() {
    for (const data of state.runs) {
        const r = data.run;
        if (r.state === 'approved') {
            Object.assign(r, { state: 'running', started_at: new Date().toISOString() });
        }
        if (r.state === 'running' && !r.stalled) {
            pushNote(data, 'progress', `Working… step ${data.events.length + 1}`);
            Object.assign(r, { last_event_at: new Date().toISOString(), cost_usd: +(r.cost_usd + 0.01).toFixed(2) });
            state.logs.push({
                ts: Date.now(),
                source: 'agents',
                level: 'debug',
                target: 'app::agents::supervisor',
                text: `Agent event run=${r.id} kind=assistant`,
            });
        }
    }
    if (Math.random() < 0.3) {
        state.logs.push({
            ts: Date.now(),
            source: 'web',
            level: 'debug',
            target: 'laravel::request',
            text: 'GET / 200 3ms status=200',
        });
    }
    if (state.logs.length > 2000) {
        state.logs.splice(0, state.logs.length - 2000);
    }
}
