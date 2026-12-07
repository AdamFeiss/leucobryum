<script setup lang="ts">
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuLabel,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { SidebarMenu, SidebarMenuButton, SidebarMenuItem } from '@/components/ui/sidebar';
import { Check, ChevronsUpDown, Terminal } from '@lucide/vue';

defineProps<{
    /** Name of the instance this page belongs to. */
    current: string | null;
    names: string[];
    /** Whether the desktop app can list and open instances. */
    canManage: boolean;
}>();
defineEmits<{ switch: [name: string]; manage: [] }>();
</script>

<template>
    <SidebarMenu>
        <SidebarMenuItem>
            <DropdownMenu>
                <DropdownMenuTrigger asChild>
                    <SidebarMenuButton
                        size="lg"
                        class="data-[state=open]:bg-sidebar-accent data-[state=open]:text-sidebar-accent-foreground"
                    >
                        <div
                            class="bg-sidebar-primary text-sidebar-primary-foreground flex aspect-square size-8 items-center justify-center rounded-lg"
                        >
                            <Terminal class="size-4" />
                        </div>
                        <div class="grid flex-1 text-left text-sm leading-tight">
                            <span class="truncate font-semibold">{{ current ?? 'Leucobryum' }}</span>
                            <span class="truncate text-xs">Leucobryum</span>
                        </div>
                        <ChevronsUpDown class="ml-auto" />
                    </SidebarMenuButton>
                </DropdownMenuTrigger>
                <DropdownMenuContent
                    class="w-(--reka-dropdown-menu-trigger-width) min-w-56 rounded-lg"
                    align="start"
                    side="bottom"
                >
                    <DropdownMenuLabel class="text-muted-foreground text-xs">Instances</DropdownMenuLabel>
                    <DropdownMenuItem
                        v-for="name in names"
                        :key="name"
                        @select="$emit('switch', name)"
                    >
                        {{ name }}
                        <Check
                            v-if="name === current"
                            class="ml-auto size-4"
                        />
                    </DropdownMenuItem>
                    <template v-if="canManage">
                        <DropdownMenuSeparator />
                        <DropdownMenuItem @select="$emit('manage')">Manage instances…</DropdownMenuItem>
                    </template>
                </DropdownMenuContent>
            </DropdownMenu>
        </SidebarMenuItem>
    </SidebarMenu>
</template>
