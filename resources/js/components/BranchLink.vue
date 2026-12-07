<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { GitBranch } from '@lucide/vue';

const props = defineProps<{ runId: number; branch: string }>();

// Checks the branch out and opens VS Code on this machine (server side).
const open = () => router.post(`/runs/${props.runId}/editor`, {}, { preserveScroll: true });
</script>

<template>
    <button
        type="button"
        class="text-muted-foreground hover:text-foreground inline-flex max-w-full cursor-pointer items-center gap-1 text-left font-mono text-xs underline-offset-2 hover:underline"
        title="Check out the branch and open it in VS Code"
        @click.prevent.stop="open"
    >
        <GitBranch class="size-3 shrink-0" />
        <span class="truncate">{{ branch }}</span>
    </button>
</template>
