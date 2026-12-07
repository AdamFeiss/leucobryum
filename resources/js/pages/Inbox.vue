<script setup lang="ts">
import FilterBar from '@/components/FilterBar.vue';
import TicketActionsMenu from '@/components/TicketActionsMenu.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import AppLayout from '@/layouts/AppLayout.vue';
import { router } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';
import { toast } from 'vue-sonner';

interface Ticket {
    id: number;
    jira_key: string;
    summary: string;
    jira_status: string;
    assignee: string | null;
    url: string;
}

defineOptions({ layout: AppLayout });
const props = defineProps<{
    tickets: Ticket[];
    total: number;
    statuses: string[];
    filters: { q: string | null; status: string | null };
}>();

const options = computed(() => props.statuses.map((value) => ({ value, label: value })));
const filtered = computed(() => props.filters.q || props.filters.status);

const selected = ref<number[]>([]);
// Drop selected tickets that a filter hides or an action removed.
watch(
    () => props.tickets,
    (tickets) => {
        const ids = new Set(tickets.map((t) => t.id));
        selected.value = selected.value.filter((id) => ids.has(id));
    },
);
const allSelected = computed(() => props.tickets.length > 0 && selected.value.length === props.tickets.length);
const toggle = (id: number, on: boolean | 'indeterminate') =>
    (selected.value = on === true ? [...selected.value, id] : selected.value.filter((x) => x !== id));
// A double click on the card body toggles it. Links, buttons and the checkbox keep their own behavior.
const toggleCard = (ticket: Ticket, event: MouseEvent) => {
    if ((event.target as HTMLElement).closest('a, button')) {
        return;
    }
    window.getSelection()?.removeAllRanges();
    toggle(ticket.id, !selected.value.includes(ticket.id));
};
const toggleAll = () => (selected.value = allSelected.value ? [] : props.tickets.map((t) => t.id));

const bulk = (path: 'dismiss' | 'start' | 'done' | 'wont-do', combined = false) => {
    const ids = props.tickets.map((t) => t.id).filter((id) => selected.value.includes(id));
    router.post(
        `/inbox/${path}`,
        { ids, combined },
        {
            preserveScroll: true,
            onSuccess: () => (selected.value = []),
            // Jira may refuse some tickets. Those stay in the inbox, and the selection too.
            onError: (errors) => toast.error(errors.status ?? 'Jira did not accept the change.'),
        },
    );
};

const act = (ticket: Ticket, action: 'approve' | 'dismiss') =>
    router.post(`/inbox/${ticket.id}/${action}`, {}, { preserveScroll: true });
const custom = (ticket: Ticket) => router.get('/runs/new', { ticket: ticket.id });
// Jira may refuse the move: the ticket then stays in the inbox and the reason shows up here.
const close = (ticket: Ticket, action: 'done' | 'wont-do') =>
    router.post(
        `/inbox/${ticket.id}/${action}`,
        {},
        {
            onError: (errors) => toast.error(errors.status ?? 'Jira did not accept the change.'),
        },
    );
const sync = () => router.post('/inbox/sync', {}, { preserveScroll: true });
</script>

<template>
    <main class="space-y-4 p-6">
        <header class="flex items-center justify-between">
            <h1 class="text-xl font-semibold">Inbox</h1>
            <Button
                variant="outline"
                @click="sync"
            >
                Sync now
            </Button>
        </header>

        <FilterBar
            :q="filters.q ?? ''"
            param="status"
            :value="filters.status ?? ''"
            :options="options"
            allLabel="All Jira statuses"
            placeholder="Search tickets: key, summary, description, assignee"
            :summary="filtered ? `${tickets.length} of ${total}` : undefined"
        />

        <p
            v-if="tickets.length === 0 && filtered"
            class="text-muted-foreground text-sm"
        >
            No ticket matches this filter.
        </p>
        <p
            v-else-if="tickets.length === 0"
            class="text-muted-foreground text-sm"
        >
            No pending tickets. New tickets assigned to you show up here.
        </p>

        <div
            v-if="tickets.length"
            class="bg-background sticky top-0 z-10 flex flex-wrap items-center gap-3 py-2"
        >
            <label class="flex items-center gap-2 text-sm">
                <Checkbox
                    :modelValue="allSelected ? true : selected.length > 0 ? 'indeterminate' : false"
                    aria-label="Select all"
                    @update:model-value="toggleAll"
                />
                {{ selected.length ? `${selected.length} selected` : 'Select all' }}
            </label>
            <template v-if="selected.length">
                <Button
                    size="sm"
                    @click="bulk('start')"
                >
                    Start {{ selected.length }} agents
                </Button>
                <Button
                    v-if="selected.length > 1"
                    size="sm"
                    variant="secondary"
                    @click="bulk('start', true)"
                >
                    Start 1 agent for all
                </Button>
                <Button
                    size="sm"
                    variant="outline"
                    @click="bulk('done')"
                >
                    Mark {{ selected.length }} as done
                </Button>
                <Button
                    size="sm"
                    variant="outline"
                    @click="bulk('wont-do')"
                >
                    Mark {{ selected.length }} as won't do
                </Button>
                <Button
                    size="sm"
                    variant="outline"
                    @click="bulk('dismiss')"
                >
                    Dismiss {{ selected.length }}
                </Button>
            </template>
        </div>
        <div class="grid grid-cols-1 items-start gap-6 md:grid-cols-2 xl:grid-cols-3">
            <Card
                v-for="ticket in tickets"
                :key="ticket.id"
                :class="selected.includes(ticket.id) && 'ring-primary ring-2'"
                @dblclick="toggleCard(ticket, $event)"
            >
                <CardHeader>
                    <CardTitle class="flex items-center gap-2">
                        <Checkbox
                            :modelValue="selected.includes(ticket.id)"
                            :aria-label="`Select ${ticket.jira_key}`"
                            @update:model-value="toggle(ticket.id, $event)"
                        />
                        <a
                            :href="ticket.url"
                            target="_blank"
                            rel="noopener"
                            class="underline"
                        >
                            {{ ticket.jira_key }}
                        </a>
                        <Badge variant="secondary">{{ ticket.jira_status }}</Badge>
                    </CardTitle>
                    <CardDescription>{{ ticket.summary }}</CardDescription>
                </CardHeader>
                <CardContent class="flex gap-2">
                    <Button
                        variant="default"
                        @click="act(ticket, 'approve')"
                    >
                        Start agent
                    </Button>
                    <Button
                        variant="outline"
                        @click="act(ticket, 'dismiss')"
                    >
                        Dismiss
                    </Button>
                    <TicketActionsMenu
                        :label="ticket.jira_key"
                        @start="act(ticket, 'approve')"
                        @custom="custom(ticket)"
                        @done="close(ticket, 'done')"
                        @wont-do="close(ticket, 'wont-do')"
                        @dismiss="act(ticket, 'dismiss')"
                    />
                </CardContent>
            </Card>
        </div>
    </main>
</template>
