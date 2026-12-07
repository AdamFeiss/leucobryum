<script setup lang="ts">
import ConnectorSettingsForm from '@/components/connectors/ConnectorSettingsForm.vue';
import ConnectorTokenForm from '@/components/connectors/ConnectorTokenForm.vue';
import WorkflowEditor from '@/components/connectors/WorkflowEditor.vue';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Separator } from '@/components/ui/separator';
import AppLayout from '@/layouts/AppLayout.vue';
import type { Catalog, ConnectorState } from '@/types';
import { router } from '@inertiajs/vue3';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    catalog: Catalog;
    connectors: { kind: string; label: string; connector: ConnectorState | null }[];
    detected?: Record<string, { source: string; summary: string } | null>;
    confirm: string;
}>();

// A runner that predates the prop sends none: show the connectors without the detected hint.
const found = (kind: string) => props.detected?.[kind] ?? null;
const setUp = (kind: string) => router.post(`/connectors/${kind}`, {}, { preserveScroll: true });
const remove = (kind: string, label: string) => {
    if (window.confirm(`Remove the ${label} connector and its token?`)) {
        router.post(`/connectors/${kind}/remove`, {}, { preserveScroll: true });
    }
};
</script>

<template>
    <main class="mx-auto max-w-5xl space-y-6 p-6">
        <div>
            <h1 class="text-xl font-semibold">Connectors</h1>
            <p class="text-muted-foreground text-sm">
                The services the runner works with, and what it does with them when a run starts or completes.
            </p>
        </div>

        <Card
            v-for="entry in connectors"
            :key="entry.kind"
        >
            <CardHeader class="flex flex-row items-center justify-between">
                <CardTitle>{{ entry.label }}</CardTitle>
                <Button
                    v-if="entry.connector"
                    variant="ghost"
                    size="sm"
                    @click="remove(entry.kind, entry.label)"
                >
                    Remove
                </Button>
            </CardHeader>
            <CardContent>
                <div
                    v-if="!entry.connector"
                    class="space-y-3"
                >
                    <template v-if="found(entry.kind)">
                        <p class="flex items-center gap-2 text-sm">
                            <Badge variant="secondary">Working</Badge>
                            Using {{ found(entry.kind)?.source }}: {{ found(entry.kind)?.summary }}
                        </p>
                        <p class="text-muted-foreground text-sm">
                            The runner already uses this. Managing it here creates a connector with these values and the
                            workflow the runner uses today. Nothing changes until you edit it.
                        </p>
                        <Button @click="setUp(entry.kind)">Manage {{ entry.label }} here</Button>
                    </template>
                    <template v-else>
                        <p class="text-muted-foreground text-sm">
                            Not set up. A new connector starts with the workflow the runner uses today.
                        </p>
                        <Button @click="setUp(entry.kind)">Set up {{ entry.label }}</Button>
                    </template>
                </div>
                <div
                    v-else
                    class="space-y-6"
                >
                    <section class="space-y-3">
                        <h2 class="text-sm font-semibold">Settings</h2>
                        <ConnectorSettingsForm
                            :kind="entry.kind"
                            :definition="catalog.kinds[entry.kind]"
                            :connector="entry.connector"
                        />
                    </section>
                    <Separator />
                    <section class="space-y-3">
                        <h2 class="text-sm font-semibold">Credentials</h2>
                        <ConnectorTokenForm
                            :kind="entry.kind"
                            :label="catalog.kinds[entry.kind].token_label"
                            :tokenSet="entry.connector.token_set"
                            :confirmWord="confirm"
                        />
                    </section>
                    <Separator />
                    <section class="space-y-3">
                        <h2 class="text-sm font-semibold">Workflow</h2>
                        <WorkflowEditor
                            :kind="entry.kind"
                            :definition="catalog.kinds[entry.kind]"
                            :events="catalog.events"
                            :steps="entry.connector.workflow"
                        />
                    </section>
                </div>
            </CardContent>
        </Card>
    </main>
</template>
