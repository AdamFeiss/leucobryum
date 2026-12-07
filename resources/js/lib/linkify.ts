import { h, onBeforeUnmount, onMounted, render, type Component, type Ref } from 'vue';

export interface Matcher {
    text: string;
    component: Component;
    props: Record<string, unknown>;
}

interface Record_ {
    node: Text;
    full: string;
    head: string;
    extras: Node[];
    hosts: HTMLElement[];
}

const SKIP = 'A,BUTTON,PRE,TEXTAREA,[data-linkified]';
const NAME_CHAR = '[\\w./-]';

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\/-]/g, '\\$&');

export function splitByMatchers(text: string, matchers: Matcher[]): Array<string | Matcher> {
    const list = matchers.filter((m) => m.text);
    if (list.length === 0) {
        return [text];
    }
    const pattern = new RegExp(`(?<!${NAME_CHAR})(${list.map((m) => escape(m.text)).join('|')})(?!${NAME_CHAR})`, 'g');
    const parts: Array<string | Matcher> = [];
    let last = 0;
    for (const match of text.matchAll(pattern)) {
        if (match.index > last) {
            parts.push(text.slice(last, match.index));
        }
        parts.push(list.find((m) => m.text === match[0])!);
        last = match.index + match[0].length;
    }
    if (last === 0) {
        return [text];
    }
    if (last < text.length) {
        parts.push(text.slice(last));
    }
    return parts;
}

/**
 * Wraps strings inside the container with a component (for example BranchLink).
 *
 * Other libraries (the markdown renderer) own the text nodes. So every original text node stays in the DOM
 * and keeps the text before the first match. The wrapper elements and the text after them are siblings.
 * Before each scan, the original text is restored. That way a later update of the text node by its owner still works.
 */
export function useLinkify(container: Ref<HTMLElement | null>, getMatchers: () => Matcher[]) {
    const records: Record_[] = [];
    let observer: MutationObserver | null = null;
    let queued = false;

    function restore() {
        for (const r of records) {
            r.hosts.forEach((host) => render(null, host));
            r.extras.forEach((node) => node.parentNode?.removeChild(node));
            if (r.node.nodeValue === r.head) {
                r.node.nodeValue = r.full;
            }
        }
        records.length = 0;
    }

    function textNodes(root: HTMLElement): Text[] {
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
            acceptNode: (node) =>
                node.parentElement?.closest(SKIP) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
        });
        const nodes: Text[] = [];
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            nodes.push(node as Text);
        }
        return nodes;
    }

    function scan() {
        queued = false;
        const root = container.value;
        if (!root) {
            return;
        }
        observer?.disconnect();
        restore();
        const matchers = getMatchers();
        for (const node of textNodes(root)) {
            const full = node.nodeValue ?? '';
            const parts = splitByMatchers(full, matchers);
            if (parts.length === 1) {
                continue;
            }
            const record: Record_ = { node, full, head: '', extras: [], hosts: [] };
            let anchor: Node = node;
            parts.forEach((part, index) => {
                if (index === 0 && typeof part === 'string') {
                    record.head = part;
                    return;
                }
                let created: Node;
                if (typeof part === 'string') {
                    created = document.createTextNode(part);
                } else {
                    const host = document.createElement('span');
                    host.dataset.linkified = '';
                    host.className = 'inline-flex max-w-full align-baseline';
                    render(h(part.component, part.props), host);
                    record.hosts.push(host);
                    created = host;
                }
                anchor.parentNode?.insertBefore(created, anchor.nextSibling);
                record.extras.push(created);
                anchor = created;
            });
            node.nodeValue = record.head;
            records.push(record);
        }
        observe();
    }

    function observe() {
        if (container.value) {
            observer?.observe(container.value, { childList: true, characterData: true, subtree: true });
        }
    }

    function schedule() {
        if (queued) {
            return;
        }
        queued = true;
        queueMicrotask(scan);
    }

    onMounted(() => {
        observer = new MutationObserver(schedule);
        scan();
    });
    onBeforeUnmount(() => {
        observer?.disconnect();
        observer = null;
        restore();
    });

    return { rescan: scan };
}
