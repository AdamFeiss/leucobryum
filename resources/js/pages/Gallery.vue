<script setup lang="ts">
// Components in every state, side by side. Served by the mock server only: open /gallery in `npm run dev:mock`.
import StateBadge from '@/components/StateBadge.vue';
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });

const states = [
    'approved',
    'triaging',
    'preparing',
    'running',
    'waiting_input',
    'paused',
    'finalizing',
    'completed',
    'failed',
    'cancelled',
];
const variants = ['default', 'secondary', 'destructive', 'outline', 'ghost', 'link'] as const;
const sizes = ['xs', 'sm', 'default', 'lg'] as const;
const badges = ['default', 'secondary', 'destructive', 'outline'] as const;
const mr = (state: string) => ({
    branch: 'feature/AUGDEV-1',
    pushed_at: '2026-12-07T10:00:00Z',
    mr: { iid: 281, title: 'x', state, web_url: '', source_branch: 'feature/AUGDEV-1' },
});
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-6 p-6">
        <Card>
            <CardHeader><CardTitle>Run states</CardTitle></CardHeader>
            <CardContent class="flex flex-wrap gap-2">
                <StateBadge
                    v-for="s in states"
                    :key="s"
                    :state="s"
                />
                <StateBadge
                    state="running"
                    stalled
                />
            </CardContent>
        </Card>

        <Card>
            <CardHeader><CardTitle>Branch and merge request</CardTitle></CardHeader>
            <CardContent class="flex flex-wrap gap-2">
                <StateBadge
                    state="completed"
                    :existing="{ branch: 'b', pushed_at: '2026-12-07T10:00:00Z', mr: null }"
                />
                <StateBadge
                    state="completed"
                    :existing="mr('opened')"
                />
                <StateBadge
                    state="completed"
                    :existing="mr('merged')"
                />
                <StateBadge
                    state="failed"
                    :existing="mr('closed')"
                />
            </CardContent>
        </Card>

        <Card>
            <CardHeader><CardTitle>Buttons</CardTitle></CardHeader>
            <CardContent class="space-y-3">
                <div
                    v-for="size in sizes"
                    :key="size"
                    class="flex flex-wrap items-center gap-2"
                >
                    <Button
                        v-for="v in variants"
                        :key="v"
                        :variant="v"
                        :size="size"
                    >
                        {{ v }} {{ size }}
                    </Button>
                    <Button
                        :size="size"
                        disabled
                    >
                        disabled
                    </Button>
                </div>
            </CardContent>
        </Card>

        <Card>
            <CardHeader><CardTitle>Badges</CardTitle></CardHeader>
            <CardContent class="flex flex-wrap gap-2">
                <Badge
                    v-for="v in badges"
                    :key="v"
                    :variant="v"
                >
                    {{ v }}
                </Badge>
            </CardContent>
        </Card>

        <Card>
            <CardHeader><CardTitle>Alerts</CardTitle></CardHeader>
            <CardContent class="space-y-3">
                <Alert>
                    <AlertTitle>Heads up</AlertTitle>
                    <AlertDescription>Something to know about.</AlertDescription>
                </Alert>
                <Alert variant="destructive">
                    <AlertTitle>Failed</AlertTitle>
                    <AlertDescription>claude exited with status 1.</AlertDescription>
                </Alert>
            </CardContent>
        </Card>

        <Card>
            <CardHeader><CardTitle>Form controls</CardTitle></CardHeader>
            <CardContent class="grid grid-cols-2 gap-4">
                <div class="space-y-1.5">
                    <Label for="g-input">Input</Label>
                    <Input
                        id="g-input"
                        placeholder="placeholder"
                    />
                </div>
                <div class="space-y-1.5">
                    <Label for="g-filled">Filled</Label>
                    <Input
                        id="g-filled"
                        modelValue="value"
                    />
                </div>
                <div class="space-y-1.5">
                    <Label for="g-invalid">Invalid</Label>
                    <Input
                        id="g-invalid"
                        aria-invalid="true"
                    />
                </div>
                <div class="space-y-1.5">
                    <Label for="g-disabled">Disabled</Label>
                    <Input
                        id="g-disabled"
                        disabled
                    />
                </div>
                <div class="col-span-2 space-y-1.5">
                    <Label for="g-text">Textarea</Label>
                    <Textarea
                        id="g-text"
                        rows="3"
                    />
                </div>
            </CardContent>
        </Card>
    </main>
</template>
