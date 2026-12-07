<script setup lang="ts">
import { computed } from 'vue';

// A text bar: "CPU ████████░░░░ 62%".
const props = withDefaults(defineProps<{ label: string; percent: number; detail?: string; width?: number }>(), {
    width: 14,
});

const filled = computed(() => Math.round((Math.min(100, Math.max(0, props.percent)) / 100) * props.width));
const tone = computed(() =>
    props.percent >= 85 ? 'text-red-500' : props.percent >= 60 ? 'text-amber-500' : 'text-emerald-500',
);
</script>

<template>
    <div class="flex items-center gap-2 font-mono text-xs whitespace-nowrap">
        <span class="text-muted-foreground w-9 shrink-0">{{ label }}</span>
        <span :class="tone">{{ '█'.repeat(filled) }}</span>
        <span class="text-muted-foreground/40 -ml-2">{{ '░'.repeat(width - filled) }}</span>
        <span class="w-9 text-right">{{ Math.round(percent) }}%</span>
        <span
            v-if="detail"
            class="text-muted-foreground"
        >
            {{ detail }}
        </span>
    </div>
</template>
