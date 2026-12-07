import type { RunEvent } from '@/types';

export type Item =
    | { type: 'text'; id: number; text: string }
    | { type: 'thinking'; id: number; text: string }
    | { type: 'tool'; id: number; toolId: string; name: string; input: unknown; output?: string; error?: boolean }
    | { type: 'note'; id: number; label: string; text: string; markdown: boolean };

/** Text of a tool result: a string, or a list of `{ text }` blocks. */
function resultText(content: unknown): string {
    if (typeof content === 'string') {
        return content;
    }
    if (Array.isArray(content)) {
        return content.map((c) => (typeof c === 'string' ? c : (c?.text ?? ''))).join('\n');
    }
    return '';
}

/** Turns the stored stream-json events into what the activity feed shows. Tool results are joined to their call. */
export function toItems(events: RunEvent[]): Item[] {
    const items: Item[] = [];
    const tools = new Map<string, Extract<Item, { type: 'tool' }>>();

    for (const event of events) {
        const p = event.payload;
        if (event.kind.startsWith('runner.')) {
            const label = event.kind.replace('runner.', '').replace('_', ' ');
            const text = String(p.text ?? '');
            if (text) {
                items.push({ type: 'note', id: event.id, label, text, markdown: label === 'result' });
            }
        } else if (event.kind === 'assistant') {
            for (const [i, block] of (p.message?.content ?? []).entries()) {
                const id = event.id * 100 + i;
                if (block.type === 'text' && block.text?.trim()) {
                    items.push({ type: 'text', id, text: block.text });
                } else if (block.type === 'thinking' && block.thinking?.trim()) {
                    items.push({ type: 'thinking', id, text: block.thinking });
                } else if (block.type === 'tool_use') {
                    const item: Extract<Item, { type: 'tool' }> = {
                        type: 'tool',
                        id,
                        toolId: block.id ?? String(id),
                        name: block.name,
                        input: block.input,
                    };
                    tools.set(item.toolId, item);
                    items.push(item);
                }
            }
        } else if (event.kind === 'user') {
            for (const block of p.message?.content ?? []) {
                const tool = block.type === 'tool_result' ? tools.get(block.tool_use_id) : undefined;
                if (!tool) {
                    continue;
                }
                tool.output = resultText(block.content);
                tool.error = block.is_error === true;
            }
        } else if (event.kind.startsWith('result') && p.is_error && p.result) {
            items.push({ type: 'note', id: event.id, label: 'error', text: String(p.result), markdown: false });
        }
    }
    return items;
}

const LANGUAGES: Record<string, string> = {
    json: 'json',
    ts: 'typescript',
    tsx: 'tsx',
    js: 'javascript',
    vue: 'vue',
    php: 'php',
    py: 'python',
    rs: 'rust',
    sql: 'sql',
    sh: 'bash',
    md: 'markdown',
    yml: 'yaml',
    yaml: 'yaml',
    css: 'css',
    html: 'html',
    xml: 'xml',
};

export function languageOf(path: string | undefined): string {
    return LANGUAGES[(path ?? '').split('.').pop()?.toLowerCase() ?? ''] ?? 'text';
}

/** The most readable code view of a tool call: the command for Bash, the new text for edits, else JSON. */
export function describeTool(name: string, input: any): { title: string; code: string; language: string } {
    const i = input ?? {};
    if (name === 'Bash') {
        return { title: i.description || 'Bash', code: String(i.command ?? ''), language: 'bash' };
    }
    if (name === 'Read') {
        return { title: `Read ${i.file_path ?? ''}`, code: '', language: 'text' };
    }
    if (name === 'Edit') {
        return {
            title: `Edit ${i.file_path ?? ''}`,
            code: String(i.new_string ?? ''),
            language: languageOf(i.file_path),
        };
    }
    if (name === 'Write') {
        return {
            title: `Write ${i.file_path ?? ''}`,
            code: String(i.content ?? ''),
            language: languageOf(i.file_path),
        };
    }
    if (name === 'Grep' || name === 'Glob') {
        return { title: `${name} ${i.pattern ?? ''}`, code: '', language: 'text' };
    }
    return { title: name.replace('mcp__runner__', 'runner: '), code: JSON.stringify(i, null, 2), language: 'json' };
}
