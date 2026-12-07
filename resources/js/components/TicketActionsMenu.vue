<script setup lang="ts">
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Ellipsis } from '@lucide/vue';

defineProps<{ label: string }>();
defineEmits<{ start: []; custom: []; done: []; wontDo: []; dismiss: [] }>();
</script>

<template>
    <DropdownMenu>
        <DropdownMenuTrigger asChild>
            <Button
                size="icon"
                variant="outline"
                class="ml-auto"
                :aria-label="`More actions for ${label}`"
            >
                <Ellipsis class="size-4" />
            </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent
            align="end"
            class="min-w-48"
        >
            <DropdownMenuItem @select="$emit('start')">Start agent</DropdownMenuItem>
            <DropdownMenuItem @select="$emit('custom')">Start custom agent…</DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem @select="$emit('done')">Mark as done</DropdownMenuItem>
            <DropdownMenuItem @select="$emit('wontDo')">Mark as won't do</DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem
                variant="destructive"
                @select="$emit('dismiss')"
            >
                Dismiss
            </DropdownMenuItem>
        </DropdownMenuContent>
    </DropdownMenu>
</template>
