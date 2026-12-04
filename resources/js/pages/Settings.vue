<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { Button, Card, CardContent, CardHeader, CardTitle } from '@aug/digisuite-ui-bundle/ui';
import AppLayout from '../layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    settings: {
        jql: string;
        max_concurrent: number;
        stall_minutes: number;
        transition_start: string;
        transition_review: string;
        skip_start_statuses: string;
        allowed_tools: string;
    };
}>();

const form = useForm({ ...props.settings });
</script>

<template>
    <main class="mx-auto max-w-3xl p-6">
        <Card>
            <CardHeader><CardTitle>Settings</CardTitle></CardHeader>
            <CardContent>
                <form class="space-y-4" @submit.prevent="form.post('/settings', { preserveScroll: true })">
                    <label class="block text-sm">
                        Jira JQL
                        <textarea v-model="form.jql" rows="3" class="mt-1 w-full rounded border p-2 font-mono text-xs" />
                    </label>
                    <div class="grid grid-cols-2 gap-3">
                        <label class="block text-sm">
                            Status when an agent starts
                            <input v-model="form.transition_start" class="mt-1 w-full rounded border p-2" />
                        </label>
                        <label class="block text-sm">
                            Status when an agent finishes
                            <input v-model="form.transition_review" class="mt-1 w-full rounded border p-2" />
                        </label>
                        <label class="col-span-2 block text-sm">
                            Do not move a ticket to the start status when it is in one of these (comma separated)
                            <input v-model="form.skip_start_statuses" class="mt-1 w-full rounded border p-2" placeholder="Review" />
                        </label>
                        <label class="block text-sm">
                            Max parallel agents
                            <input v-model.number="form.max_concurrent" type="number" min="1" max="10" class="mt-1 w-full rounded border p-2" />
                        </label>
                        <label class="block text-sm">
                            Stalled after (minutes without output)
                            <input v-model.number="form.stall_minutes" type="number" min="1" class="mt-1 w-full rounded border p-2" />
                        </label>
                    </div>
                    <label class="block text-sm">
                        Tools agents may use without asking (comma separated)
                        <textarea v-model="form.allowed_tools" rows="4" class="mt-1 w-full rounded border p-2 font-mono text-xs" />
                    </label>
                    <p v-for="(message, field) in form.errors" :key="field" class="text-sm text-red-600">{{ message }}</p>
                    <Button type="submit" variant="primary" :disabled="form.processing">Save</Button>
                    <span v-if="form.recentlySuccessful" class="text-sm">Saved.</span>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
