<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import AppLayout from '../layouts/AppLayout.vue';
import { Badge, Button, Card, CardContent, CardDescription, CardHeader, CardTitle } from '@aug/digisuite-ui-bundle/ui';

interface Ticket {
    id: number;
    jira_key: string;
    summary: string;
    jira_status: string;
    assignee: string | null;
    url: string;
}

defineOptions({ layout: AppLayout });
defineProps<{ tickets: Ticket[] }>();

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

        <p v-if="tickets.length === 0" class="text-muted-foreground text-sm">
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
                <Button variant="primary" @click="act(ticket, 'approve')">Start agent</Button>
                <Button variant="ghost" @click="act(ticket, 'dismiss')">Dismiss</Button>
            </CardContent>
        </Card>
    </main>
</template>
