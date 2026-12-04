<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed } from 'vue';
import AppLayout from '@/layouts/AppLayout.vue';
import FilterBar from '@/components/FilterBar.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';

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

const act = (ticket: Ticket, action: 'approve' | 'dismiss') =>
    router.post(`/inbox/${ticket.id}/${action}`, {}, { preserveScroll: true });
const sync = () => router.post('/inbox/sync', {}, { preserveScroll: true });
</script>

<template>
    <main class="mx-auto max-w-4xl space-y-4 p-6">
        <header class="flex items-center justify-between">
            <h1 class="text-xl font-semibold">Inbox</h1>
            <Button variant="outline" @click="sync">Sync now</Button>
        </header>

        <FilterBar
            :q="filters.q ?? ''"
            param="status"
            :value="filters.status ?? ''"
            :options="options"
            all-label="All Jira statuses"
            placeholder="Search tickets: key, summary, description, assignee"
            :summary="filtered ? `${tickets.length} of ${total}` : undefined"
        />

        <p v-if="tickets.length === 0 && filtered" class="text-muted-foreground text-sm">No ticket matches this filter.</p>
        <p v-else-if="tickets.length === 0" class="text-muted-foreground text-sm">
            No pending tickets. New tickets assigned to you show up here.
        </p>

        <Card v-for="ticket in tickets" :key="ticket.id">
            <CardHeader>
                <CardTitle class="flex items-center gap-2">
                    <a :href="ticket.url" target="_blank" rel="noopener" class="underline">{{ ticket.jira_key }}</a>
                    <Badge variant="secondary">{{ ticket.jira_status }}</Badge>
                </CardTitle>
                <CardDescription>{{ ticket.summary }}</CardDescription>
            </CardHeader>
            <CardContent class="flex gap-2">
                <Button variant="default" @click="act(ticket, 'approve')">Start agent</Button>
                <Button variant="ghost" @click="act(ticket, 'dismiss')">Dismiss</Button>
            </CardContent>
        </Card>
    </main>
</template>
