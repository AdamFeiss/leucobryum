<script setup lang="ts">
import { Badge } from '@/components/ui/badge';
import type { Run } from '@/types';
import { GitMerge, GitPullRequest, GitPullRequestClosed, Upload } from '@lucide/vue';
import { computed } from 'vue';

const props = defineProps<{ state: string; stalled?: boolean; existing?: Run['existing'] }>();

const variant = computed(() => {
    if (props.stalled || props.state === 'failed') {
        return 'destructive';
    }
    if (['waiting_input', 'completed'].includes(props.state)) {
        return 'default';
    }
    if (props.state === 'running') {
        return 'secondary';
    }
    return 'outline';
});
// Waiting for input needs the user, so it pulses. Not for people who asked their system for less motion.
const pulse = computed(() => props.state === 'waiting_input' && !props.stalled);
const label = computed(() => (props.stalled ? `${props.state} (stalled)` : props.state).replace('_', ' '));

// What happened to the branch after the run: pushed, and the state of its merge request.
const mr = computed(() => props.existing?.mr ?? null);
const pushed = computed(() => Boolean(props.existing?.pushed_at) && !mr.value);
const mrState = computed(() => {
    const state = mr.value?.state;
    if (state === 'merged') {
        return { text: 'merged', icon: GitMerge, class: 'text-violet-600 dark:text-violet-400' };
    }
    if (state === 'closed') {
        return { text: 'closed', icon: GitPullRequestClosed, class: 'text-destructive' };
    }
    return { text: 'open', icon: GitPullRequest, class: 'text-emerald-600 dark:text-emerald-400' };
});
</script>

<template>
    <span class="inline-flex flex-wrap items-center gap-1">
        <Badge
            :variant="variant"
            :class="pulse && 'motion-safe:animate-pulse'"
        >
            {{ label }}
        </Badge>
        <Badge
            v-if="pushed"
            variant="outline"
            class="gap-1"
        >
            <Upload class="size-3" />
            pushed
        </Badge>
        <Badge
            v-if="mr"
            variant="outline"
            class="gap-1"
            :class="mrState.class"
        >
            <component
                :is="mrState.icon"
                class="size-3"
            />
            MR !{{ mr.iid }} {{ mrState.text }}
        </Badge>
    </span>
</template>
