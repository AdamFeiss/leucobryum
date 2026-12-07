<script setup lang="ts">
import Activity from '@/components/Activity.vue';
import { CodeBlock, CodeBlockActions, CodeBlockCopyButton } from '@/components/ai-elements/code-block';
import { MessageResponse } from '@/components/ai-elements/message';
import BranchLink from '@/components/BranchLink.vue';
import LinkifyBranch from '@/components/LinkifyBranch.vue';
import RunEditForm from '@/components/RunEditForm.vue';
import RunFollowUp from '@/components/RunFollowUp.vue';
import StateBadge from '@/components/StateBadge.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import AppLayout from '@/layouts/AppLayout.vue';
import { TERMINAL, type InputRequest, type Run, type RunEvent, type RunTask, type Ticket } from '@/types';
import { router } from '@inertiajs/vue3';
import { Circle, CircleCheck, Code, LoaderCircle } from '@lucide/vue';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    run: Run;
    ticket: Ticket | null;
    extra_tickets?: Ticket[];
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
        if (!finished.value) {
            router.reload({
                only: ['run', 'tasks', 'events', 'inputs', 'diff_stat'],
            });
        }
    }, 2000);
});
onBeforeUnmount(() => window.clearInterval(timer));

const post = (action: string) => router.post(`/runs/${props.run.id}/${action}`, {}, { preserveScroll: true });
const answer = (input: InputRequest, value: string) =>
    router.post(`/runs/${props.run.id}/inputs/${input.id}/answer`, { answer: value }, { preserveScroll: true });
// One request for all of them: separate visits would cancel each other.
const allowAll = () =>
    router.post(`/runs/${props.run.id}/permissions/answer`, { answer: 'allow' }, { preserveScroll: true });
const free = ref<Record<number, string>>({});

const canPause = computed(() => props.run.state === 'running' || props.run.state === 'waiting_input');
const canResume = computed(() => props.run.state === 'paused' && props.run.desired_state !== 'run');
// A merged or closed MR takes no more pushes: a push would open a new one. New work is a new run.
const mrFinished = computed(() => ['merged', 'closed'].includes(props.run.existing?.mr?.state ?? ''));
// A finished run keeps its agent session: a message continues it in a recreated worktree.
const canMessage = computed(
    () => Boolean(props.run.session_id) && ['completed', 'failed', 'cancelled'].includes(props.run.state),
);
const editing = ref(false);
const canEdit = computed(() => ['approved', 'failed', 'cancelled'].includes(props.run.state));
const canDelete = computed(() => canEdit.value || props.run.state === 'completed');
const destroy = () => {
    if (window.confirm(`Delete run #${props.run.id}? Its worktree and history are removed.`)) {
        post('delete');
    }
};
const canCancel = computed(() => !finished.value);
const pausedWaiting = computed(() => props.run.state === 'paused' && props.run.desired_state === 'run');
</script>

<template>
    <main class="space-y-4 p-6">
        <header class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex flex-col gap-2">
                <h1 class="text-xl font-semibold">
                    <a
                        v-if="ticket"
                        :href="ticket.url"
                        target="_blank"
                        rel="noopener"
                        class="underline"
                    >
                        {{ ticket.jira_key }}
                    </a>
                    <template v-else>Run #{{ run.id }}</template>
                    <span
                        v-if="ticket"
                        class="ml-2 font-normal"
                    >
                        {{ ticket.summary }}
                    </span>
                </h1>
                <p
                    v-if="extra_tickets?.length"
                    class="text-sm"
                >
                    Also:
                    <a
                        v-for="t in extra_tickets"
                        :key="t.id"
                        :href="t.url"
                        target="_blank"
                        rel="noopener"
                        :title="t.summary"
                        class="mr-2 underline"
                    >
                        {{ t.jira_key }}
                    </a>
                </p>
                <p class="text-muted-foreground text-sm">
                    <StateBadge
                        :state="run.state"
                        :stalled="run.stalled"
                        :existing="run.existing"
                    />
                    ${{ run.cost_usd.toFixed(2) }} · {{ run.input_tokens + run.output_tokens }} tokens
                    <span v-if="pausedWaiting">· waiting for the supervisor to resume</span>
                </p>
            </div>
            <div class="flex gap-2">
                <Button
                    v-if="canPause"
                    variant="outline"
                    @click="post('pause')"
                >
                    Pause
                </Button>
                <Button
                    v-if="canResume"
                    variant="default"
                    @click="post('resume')"
                >
                    Resume
                </Button>
                <Button
                    v-if="run.state === 'failed' || run.state === 'cancelled'"
                    variant="default"
                    @click="post('retry')"
                >
                    Retry
                </Button>
                <Button
                    v-if="run.branch"
                    variant="outline"
                    title="Checks the branch out and opens it in VS Code on this machine"
                    @click="post('editor')"
                >
                    <Code />
                    Open in VS Code
                </Button>
                <Button
                    v-if="run.existing?.mr?.web_url"
                    variant="outline"
                    asChild
                >
                    <a
                        :href="run.existing.mr.web_url"
                        target="_blank"
                        rel="noopener"
                    >
                        MR !{{ run.existing.mr.iid }}
                    </a>
                </Button>
                <Button
                    v-if="run.branch && diff_stat && !mrFinished"
                    variant="outline"
                    @click="post('push')"
                >
                    {{ run.existing?.mr ? 'Push update' : 'Push & open MR' }}
                </Button>
                <Button
                    v-if="canEdit"
                    variant="outline"
                    @click="editing = !editing"
                >
                    Edit
                </Button>
                <Button
                    v-if="canDelete"
                    variant="destructive"
                    @click="destroy"
                >
                    Delete
                </Button>
                <Button
                    v-if="canCancel"
                    variant="destructive"
                    @click="post('cancel')"
                >
                    Cancel
                </Button>
            </div>
        </header>

        <RunEditForm
            v-if="editing && canEdit"
            :run="run"
            @done="editing = false"
            @cancel="editing = false"
        />

        <RunFollowUp
            v-if="canMessage"
            :runId="run.id"
        />

        <p
            v-if="run.error"
            class="rounded border border-red-300 p-3 text-sm text-red-700"
        >
            {{ run.error }}
        </p>

        <Card
            v-if="permissions.length"
            class="border-primary"
        >
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle>
                    {{
                        permissions.length === 1
                            ? 'The agent asks for permission'
                            : `The agent asks for ${permissions.length} permissions`
                    }}
                </CardTitle>
                <Button
                    v-if="permissions.length > 1"
                    size="sm"
                    @click="allowAll"
                >
                    Allow all
                </Button>
            </CardHeader>
            <CardContent class="divide-y">
                <div
                    v-for="{ input, tool, detail } in permissions"
                    :key="input.id"
                    class="flex flex-col gap-3 py-3 first:pt-0 last:pb-0"
                >
                    <div class="min-w-0 space-y-1">
                        <Badge variant="outline">{{ tool }}</Badge>
                        <CodeBlock
                            :code="detail"
                            :language="tool === 'Bash' ? 'bash' : 'json'"
                            class="max-h-56 max-w-full overflow-auto"
                        >
                            <CodeBlockActions><CodeBlockCopyButton /></CodeBlockActions>
                        </CodeBlock>
                    </div>
                    <div class="flex shrink-0 flex-wrap gap-2">
                        <Button
                            size="sm"
                            @click="answer(input, 'allow')"
                        >
                            Allow
                        </Button>
                        <Button
                            size="sm"
                            variant="secondary"
                            @click="answer(input, 'allow_always')"
                        >
                            Always allow {{ tool }}
                        </Button>
                        <Button
                            size="sm"
                            variant="outline"
                            @click="answer(input, 'deny')"
                        >
                            Deny
                        </Button>
                    </div>
                </div>
            </CardContent>
        </Card>

        <Card
            v-for="input in openQuestions"
            :key="input.id"
            class="border-primary"
        >
            <CardHeader><CardTitle>The agent asks a question</CardTitle></CardHeader>
            <CardContent class="space-y-3">
                <div class="text-sm"><MessageResponse :content="input.question" /></div>
                <div
                    v-if="input.options?.length"
                    class="flex flex-wrap gap-2"
                >
                    <Button
                        v-for="option in input.options"
                        :key="option"
                        variant="outline"
                        @click="answer(input, option)"
                    >
                        {{ option }}
                    </Button>
                </div>
                <form
                    class="flex gap-2"
                    @submit.prevent="free[input.id] && answer(input, free[input.id])"
                >
                    <Input
                        v-model="free[input.id]"
                        placeholder="Your answer, or more instructions for the agent"
                    />
                    <Button type="submit">Send</Button>
                </form>
            </CardContent>
        </Card>

        <div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_26rem]">
            <LinkifyBranch
                class="min-w-0 space-y-4"
                :runId="run.id"
                :branch="run.branch"
            >
                <Card v-if="run.result?.summary_md">
                    <CardHeader><CardTitle>Result</CardTitle></CardHeader>
                    <CardContent class="space-y-3 text-sm">
                        <MessageResponse :content="run.result.summary_md" />
                        <template v-if="run.result.findings_md">
                            <h4 class="text-muted-foreground text-xs font-medium tracking-wide uppercase">Findings</h4>
                            <MessageResponse :content="run.result.findings_md" />
                        </template>
                    </CardContent>
                </Card>
                <Activity :events="events" />
            </LinkifyBranch>

            <div class="space-y-4">
                <Card>
                    <CardHeader><CardTitle>Tasks</CardTitle></CardHeader>
                    <CardContent>
                        <p
                            v-if="tasks.length === 0"
                            class="text-muted-foreground text-sm"
                        >
                            No tasks reported.
                        </p>
                        <ul class="space-y-1 text-sm">
                            <li
                                v-for="task in tasks"
                                :key="task.id"
                                class="flex items-start gap-2"
                            >
                                <CircleCheck
                                    v-if="task.status === 'done'"
                                    class="mt-0.5 size-4 shrink-0 text-emerald-600"
                                />
                                <LoaderCircle
                                    v-else-if="task.status === 'in_progress'"
                                    class="mt-0.5 size-4 shrink-0 animate-spin"
                                />
                                <Circle
                                    v-else
                                    class="text-muted-foreground mt-0.5 size-4 shrink-0"
                                />
                                <span>{{ task.title }}</span>
                            </li>
                        </ul>
                    </CardContent>
                </Card>
                <Card v-if="run.triage">
                    <CardHeader><CardTitle>Triage</CardTitle></CardHeader>
                    <CardContent class="space-y-1 text-sm">
                        <p>
                            <b>Repo:</b>
                            {{ run.triage.repo }} ·
                            <b>Kind:</b>
                            {{ run.triage.kind }}
                        </p>
                        <p v-if="run.triage.app">
                            <b>App:</b>
                            {{ run.triage.app }}
                        </p>
                        <p>{{ run.triage.plan }}</p>
                        <p
                            v-if="run.branch"
                            class="text-muted-foreground break-all"
                        >
                            <BranchLink
                                :runId="run.id"
                                :branch="run.branch"
                            />
                            <br />
                            {{ run.worktree_path }}
                        </p>
                        <p
                            v-if="run.container_name"
                            class="text-muted-foreground"
                        >
                            Sidecar: {{ run.container_name }}
                        </p>
                        <p v-if="run.existing?.branch">
                            <b>Continuing</b>
                            existing branch
                            <span class="break-all">{{ run.existing.branch }}</span>
                        </p>
                        <p v-if="run.existing?.mr">
                            <b>MR</b>
                            <a
                                :href="run.existing.mr.web_url"
                                target="_blank"
                                rel="noopener"
                                class="underline"
                            >
                                !{{ run.existing.mr.iid }}
                            </a>
                            ({{ run.existing.mr.state }})
                        </p>
                    </CardContent>
                </Card>
            </div>
        </div>
        <Card v-if="diff_stat">
            <CardHeader><CardTitle>Changes</CardTitle></CardHeader>
            <CardContent>
                <CodeBlock
                    :code="diff_stat"
                    language="diff"
                    class="max-h-[32rem] overflow-auto"
                />
            </CardContent>
        </Card>
    </main>
</template>
