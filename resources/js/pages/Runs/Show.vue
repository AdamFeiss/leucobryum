<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import StateBadge from '@/components/StateBadge.vue';
import { TERMINAL, type InputRequest, type Run, type RunEvent, type RunTask, type Ticket } from '@/types';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    run: Run;
    ticket: Ticket | null;
    tasks: RunTask[];
    events: RunEvent[];
    inputs: InputRequest[];
    diff_stat: string | null;
}>();

const finished = computed(() => TERMINAL.includes(props.run.state));
const openInputs = computed(() => props.inputs.filter((i) => i.answer === null));
const openQuestions = computed(() => openInputs.value.filter((i) => i.kind !== 'permission'));

// Permission requests come as "Allow <tool>? <json input>". Show them as one list, not one card each.
const permissions = computed(() =>
    openInputs.value
        .filter((i) => i.kind === 'permission')
        .map((input) => {
            const match = /^Allow (\S+?)\? ([\s\S]*)$/.exec(input.question);
            const tool = match?.[1] ?? 'tool';
            let detail = match?.[2] ?? input.question;
            try {
                const parsed = JSON.parse(detail);
                detail = parsed.command ?? parsed.file_path ?? parsed.url ?? JSON.stringify(parsed, null, 2);
            } catch {
                // keep the raw text
            }
            return { input, tool, detail };
        }),
);

let timer: number | undefined;
onMounted(() => {
    timer = window.setInterval(() => {
        if (!finished.value) router.reload({ only: ['run', 'tasks', 'events', 'inputs', 'diff_stat'] });
    }, 2000);
});
onBeforeUnmount(() => window.clearInterval(timer));

const post = (action: string) => router.post(`/runs/${props.run.id}/${action}`, {}, { preserveScroll: true });
const answer = (input: InputRequest, value: string) =>
    router.post(`/runs/${props.run.id}/inputs/${input.id}/answer`, { answer: value }, { preserveScroll: true });
const allowAll = () => permissions.value.forEach(({ input }) => answer(input, 'allow'));
const free = ref<Record<number, string>>({});

const log = ref<HTMLElement | null>(null);
watch(
    () => props.events.length,
    () => requestAnimationFrame(() => log.value && (log.value.scrollTop = log.value.scrollHeight)),
);

function describe(event: RunEvent): { label: string; text: string } {
    const p = event.payload;
    if (event.kind.startsWith('runner.')) return { label: event.kind.replace('runner.', ''), text: p.text ?? '' };
    if (event.kind === 'assistant') {
        const parts = (p.message?.content ?? []).map((b: any) =>
            b.type === 'text' ? b.text : b.type === 'tool_use' ? `🔧 ${b.name} ${JSON.stringify(b.input).slice(0, 200)}` : '',
        );
        return { label: 'agent', text: parts.filter(Boolean).join('\n') };
    }
    if (event.kind.startsWith('result')) return { label: 'result', text: p.result ?? '' };
    if (event.kind === 'user') return { label: 'tool result', text: '' };
    return { label: event.kind, text: '' };
}
const visible = computed(() => props.events.map((e) => ({ e, d: describe(e) })).filter(({ d }) => d.text));

const canPause = computed(() => props.run.state === 'running' || props.run.state === 'waiting_input');
const canResume = computed(() => props.run.state === 'paused' && props.run.desired_state !== 'run');
const canCancel = computed(() => !finished.value);
const pausedWaiting = computed(() => props.run.state === 'paused' && props.run.desired_state === 'run');
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-4 p-6">
        <header class="flex flex-wrap items-center justify-between gap-3">
            <div>
                <h1 class="text-xl font-semibold">
                    <a v-if="ticket" :href="ticket.url" target="_blank" rel="noopener" class="underline">{{ ticket.jira_key }}</a>
                    <template v-else>Run #{{ run.id }}</template>
                    <span v-if="ticket" class="ml-2 font-normal">{{ ticket.summary }}</span>
                </h1>
                <p class="text-muted-foreground text-sm">
                    <StateBadge :state="run.state" :stalled="run.stalled" />
                    ${{ run.cost_usd.toFixed(2) }} · {{ run.input_tokens + run.output_tokens }} tokens
                    <span v-if="pausedWaiting"> · waiting for the supervisor to resume</span>
                </p>
            </div>
            <div class="flex gap-2">
                <Button v-if="canPause" variant="outline" @click="post('pause')">Pause</Button>
                <Button v-if="canResume" variant="default" @click="post('resume')">Resume</Button>
                <Button v-if="run.state === 'failed'" variant="default" @click="post('retry')">Retry</Button>
                <Button v-if="run.branch" variant="outline" @click="post('push')">Push &amp; open MR</Button>
                <Button v-if="canCancel" variant="destructive" @click="post('cancel')">Cancel</Button>
            </div>
        </header>

        <p v-if="run.error" class="rounded border border-red-300 p-3 text-sm text-red-700">{{ run.error }}</p>

        <Card v-if="permissions.length" class="border-primary">
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle>
                    {{ permissions.length === 1 ? 'The agent asks for permission' : `The agent asks for ${permissions.length} permissions` }}
                </CardTitle>
                <Button v-if="permissions.length > 1" size="sm" @click="allowAll">Allow all</Button>
            </CardHeader>
            <CardContent class="divide-y">
                <div v-for="{ input, tool, detail } in permissions" :key="input.id" class="flex flex-wrap items-start gap-3 py-3 first:pt-0 last:pb-0">
                    <div class="min-w-0 flex-1 space-y-1">
                        <Badge variant="outline">{{ tool }}</Badge>
                        <pre class="bg-muted max-h-40 overflow-auto rounded-md p-2 font-mono text-xs whitespace-pre-wrap">{{ detail }}</pre>
                    </div>
                    <div class="flex shrink-0 flex-wrap gap-2">
                        <Button size="sm" @click="answer(input, 'allow')">Allow</Button>
                        <Button size="sm" variant="secondary" @click="answer(input, 'allow_always')">Always allow {{ tool }}</Button>
                        <Button size="sm" variant="outline" @click="answer(input, 'deny')">Deny</Button>
                    </div>
                </div>
            </CardContent>
        </Card>

        <Card v-for="input in openQuestions" :key="input.id" class="border-primary">
            <CardHeader><CardTitle>The agent asks a question</CardTitle></CardHeader>
            <CardContent class="space-y-3">
                <pre class="text-sm whitespace-pre-wrap">{{ input.question }}</pre>
                <div v-if="input.options?.length" class="flex flex-wrap gap-2">
                    <Button v-for="option in input.options" :key="option" variant="outline" @click="answer(input, option)">{{ option }}</Button>
                </div>
                <form class="flex gap-2" @submit.prevent="free[input.id] && answer(input, free[input.id])">
                    <Input v-model="free[input.id]" placeholder="Your answer" />
                    <Button type="submit">Send</Button>
                </form>
            </CardContent>
        </Card>

        <div class="grid gap-4 md:grid-cols-3">
            <Card class="md:col-span-2">
                <CardHeader><CardTitle>Activity</CardTitle></CardHeader>
                <CardContent>
                    <div ref="log" class="max-h-[28rem] space-y-2 overflow-y-auto text-sm">
                        <p v-if="visible.length === 0" class="text-muted-foreground">Nothing yet.</p>
                        <div v-for="{ e, d } in visible" :key="e.id">
                            <span class="text-muted-foreground text-xs uppercase">{{ d.label }}</span>
                            <pre class="font-sans whitespace-pre-wrap">{{ d.text }}</pre>
                        </div>
                    </div>
                </CardContent>
            </Card>

            <div class="space-y-4">
                <Card>
                    <CardHeader><CardTitle>Tasks</CardTitle></CardHeader>
                    <CardContent>
                        <p v-if="tasks.length === 0" class="text-muted-foreground text-sm">No tasks reported.</p>
                        <ul class="space-y-1 text-sm">
                            <li v-for="task in tasks" :key="task.id">
                                {{ task.status === 'done' ? '✅' : task.status === 'in_progress' ? '🔄' : '⬜' }} {{ task.title }}
                            </li>
                        </ul>
                    </CardContent>
                </Card>
                <Card v-if="run.triage">
                    <CardHeader><CardTitle>Triage</CardTitle></CardHeader>
                    <CardContent class="space-y-1 text-sm">
                        <p><b>Repo:</b> {{ run.triage.repo }} · <b>Kind:</b> {{ run.triage.kind }}</p>
                        <p v-if="run.triage.app"><b>App:</b> {{ run.triage.app }}</p>
                        <p>{{ run.triage.plan }}</p>
                        <p v-if="run.branch" class="text-muted-foreground break-all">{{ run.branch }}<br />{{ run.worktree_path }}</p>
                        <p v-if="run.container_name" class="text-muted-foreground">Sidecar: {{ run.container_name }}</p>
                        <p v-if="run.existing?.branch">
                            <b>Continuing</b> existing branch
                            <span class="break-all">{{ run.existing.branch }}</span>
                        </p>
                        <p v-if="run.existing?.mr">
                            <b>MR</b>
                            <a :href="run.existing.mr.web_url" target="_blank" rel="noopener" class="underline">
                                !{{ run.existing.mr.iid }}
                            </a>
                            ({{ run.existing.mr.state }})
                        </p>
                    </CardContent>
                </Card>
                <Card v-if="diff_stat">
                    <CardHeader><CardTitle>Changes</CardTitle></CardHeader>
                    <CardContent><pre class="overflow-x-auto text-xs">{{ diff_stat }}</pre></CardContent>
                </Card>
            </div>
        </div>
    </main>
</template>
