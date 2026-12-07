<script setup lang="ts">
import { computed } from 'vue';

// A history graph made of block characters, like btop's: each column is one reading, 0 to 100.
const props = withDefaults(defineProps<{ values: number[]; rows?: number; width?: number }>(), { rows: 4, width: 60 });

const BLOCKS = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

const tone = (value: number) => (value >= 85 ? 'text-red-500' : value >= 60 ? 'text-amber-500' : 'text-emerald-500');

const columns = computed(() => {
    const shown = props.values.slice(-props.width);
    const padded = [...Array<number | null>(props.width - shown.length).fill(null), ...shown];
    return padded.map((value) => ({ value, tone: value === null ? '' : tone(value) }));
});

/** The character of one cell. Row 0 is the top row. */
const cell = (value: number | null, row: number) => {
    if (value === null) {
        return ' ';
    }
    const filled = (Math.min(100, Math.max(0, value)) / 100) * props.rows * 8;
    const base = (props.rows - 1 - row) * 8;
    return BLOCKS[Math.round(Math.min(8, Math.max(0, filled - base)))];
};
</script>

<template>
    <div
        class="font-mono leading-[1.05] select-none"
        aria-hidden="true"
    >
        <div
            v-for="row in rows"
            :key="row"
            class="flex"
        >
            <span
                v-for="(column, i) in columns"
                :key="i"
                :class="column.tone"
                class="w-[1ch] shrink-0"
            >
                {{ cell(column.value, row - 1) }}
            </span>
        </div>
    </div>
</template>
