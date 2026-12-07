<script setup lang="ts">
import { Toaster } from '@/components/ui/sonner';
import { onBeforeUnmount, onMounted } from 'vue';
import { toast } from 'vue-sonner';

interface Entry {
    ts: number;
    source: string;
    text: string;
}

// Shows each new error line of the runtime log as a toast.
let cursor: number | null = null;
let timer: number | undefined;

const poll = async () => {
    try {
        const url = cursor === null ? '/api/log-errors' : `/api/log-errors?since=${cursor}`;
        const response = await fetch(url, { headers: { Accept: 'application/json' } });
        const body: { cursor: number; errors: Entry[] } = await response.json();
        cursor = body.cursor;
        for (const entry of body.errors) {
            toast.error(entry.source ? `Error in ${entry.source}` : 'Runtime error', {
                id: `${entry.ts}`,
                description: entry.text,
                duration: 10000,
                action: { label: 'Logs', onClick: () => (window.location.href = '/logs?level=error') },
            });
        }
    } catch {
        // The server is restarting. The next poll retries.
    }
};

onMounted(() => {
    void poll();
    timer = window.setInterval(poll, 3000);
});
onBeforeUnmount(() => window.clearInterval(timer));
</script>

<template>
    <Toaster
        richColors
        closeButton
        position="bottom-right"
    />
</template>
