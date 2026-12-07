<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';
import { useForm } from '@inertiajs/vue3';

defineOptions({ layout: AppLayout });
const props = defineProps<{
    settings: {
        jql: string;
        max_concurrent: number;
        stall_minutes: number;
        transition_start: string;
        transition_review: string;
        skip_start_statuses: string;
        transition_via: string;
        allowed_tools: string;
        yolo: boolean;
    };
}>();

const form = useForm({ ...props.settings });
</script>

<template>
    <main class="mx-auto max-w-5xl p-6">
        <Card>
            <CardHeader><CardTitle>Settings</CardTitle></CardHeader>
            <CardContent>
                <form
                    class="space-y-4"
                    @submit.prevent="form.post('/settings', { preserveScroll: true })"
                >
                    <div class="space-y-1.5">
                        <Label>Jira JQL</Label>
                        <Textarea
                            v-model="form.jql"
                            rows="3"
                            class="font-mono text-xs"
                        />
                    </div>
                    <div class="grid grid-cols-2 gap-3">
                        <div class="space-y-1.5">
                            <Label>Status when an agent starts</Label>
                            <Input v-model="form.transition_start" />
                        </div>
                        <div class="space-y-1.5">
                            <Label>Status when an agent finishes</Label>
                            <Input v-model="form.transition_review" />
                        </div>
                        <div class="col-span-2 space-y-1.5">
                            <Label>
                                Do not move a ticket to the start status when it is in one of these (comma separated)
                            </Label>
                            <Input
                                v-model="form.skip_start_statuses"
                                placeholder="Review"
                            />
                        </div>
                        <div class="col-span-2 space-y-1.5">
                            <Label>Statuses a ticket may pass through to reach those (in order, comma separated)</Label>
                            <Input
                                v-model="form.transition_via"
                                placeholder="Ready for Development,In Arbeit"
                            />
                            <p class="text-muted-foreground text-xs">
                                A ticket in "Entwurf" cannot go to "In Arbeit" directly. It goes to "Ready for
                                Development" first.
                            </p>
                        </div>
                        <div class="space-y-1.5">
                            <Label>Max parallel agents</Label>
                            <Input
                                v-model.number="form.max_concurrent"
                                type="number"
                                min="1"
                                max="10"
                            />
                        </div>
                        <div class="space-y-1.5">
                            <Label>Stalled after (minutes without output)</Label>
                            <Input
                                v-model.number="form.stall_minutes"
                                type="number"
                                min="1"
                            />
                        </div>
                    </div>
                    <div class="space-y-1.5">
                        <Label>Tools agents may use without asking (comma separated)</Label>
                        <Textarea
                            v-model="form.allowed_tools"
                            rows="4"
                            class="font-mono text-xs"
                        />
                    </div>
                    <div class="flex items-start gap-3">
                        <Checkbox
                            id="yolo"
                            v-model="form.yolo"
                            class="mt-0.5"
                        />
                        <div class="space-y-1">
                            <Label for="yolo">YOLO mode</Label>
                            <p class="text-muted-foreground text-xs">
                                Agents run every tool without asking, including any shell command. The list above is
                                ignored. Applies to runs that start or resume after saving.
                            </p>
                        </div>
                    </div>
                    <p
                        v-for="(message, field) in form.errors"
                        :key="field"
                        class="text-destructive text-sm"
                    >
                        {{ message }}
                    </p>
                    <Button
                        type="submit"
                        variant="default"
                        :disabled="form.processing"
                    >
                        Save
                    </Button>
                    <span
                        v-if="form.recentlySuccessful"
                        class="text-sm"
                    >
                        Saved.
                    </span>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
