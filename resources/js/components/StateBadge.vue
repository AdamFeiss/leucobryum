<script setup lang="ts">
import { Badge } from '@aug/digisuite-ui-bundle/ui';
import { computed } from 'vue';

const props = defineProps<{ state: string; stalled?: boolean }>();

const variant = computed(() => {
    if (props.stalled || props.state === 'failed') return 'destructive';
    if (['running', 'waiting_input'].includes(props.state)) return 'default';
    if (props.state === 'completed') return 'secondary';
    return 'outline';
});
const label = computed(() => (props.stalled ? `${props.state} (stalled)` : props.state).replace('_', ' '));
</script>

<template>
    <Badge :variant="variant">{{ label }}</Badge>
</template>
