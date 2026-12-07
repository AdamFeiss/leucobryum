<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import AppLayout from '@/layouts/AppLayout.vue';
import type { Ticket } from '@/types';
import { useForm } from '@inertiajs/vue3';

defineOptions({ layout: AppLayout });
// Set when the form was opened from an inbox ticket: the run works on it and the text is extra instructions.
const props = defineProps<{ ticket?: Pick<Ticket, 'id' | 'jira_key' | 'summary' | 'url'> | null }>();

const form = useForm({
    prompt: '',
    repo: '',
    app: '',
    kind: 'implement',
    flags: '',
    ticket_id: props.ticket?.id ?? null,
});
</script>

<template>
    <main class="mx-auto max-w-5xl p-6">
        <Card>
            <CardHeader>
                <CardTitle>{{ ticket ? `Custom run for ${ticket.jira_key}` : 'New run' }}</CardTitle>
                <CardDescription v-if="ticket">{{ ticket.summary }}</CardDescription>
            </CardHeader>
            <CardContent>
                <form
                    class="space-y-4"
                    @submit.prevent="form.post('/runs')"
                >
                    <div class="space-y-1.5">
                        <Label for="prompt">
                            {{ ticket ? 'Additional instructions' : 'What should the agent do?' }}
                        </Label>
                        <Textarea
                            id="prompt"
                            v-model="form.prompt"
                            rows="6"
                            required
                        />
                    </div>
                    <p
                        v-if="form.errors.prompt"
                        class="text-destructive text-sm"
                    >
                        {{ form.errors.prompt }}
                    </p>
                    <p class="text-muted-foreground text-sm">Leave the repository empty to let the agent pick one.</p>
                    <div class="grid grid-cols-3 gap-3">
                        <div class="space-y-1.5">
                            <Label for="repo">Repository</Label>
                            <Input
                                id="repo"
                                v-model="form.repo"
                                placeholder="invoicehub"
                            />
                        </div>
                        <div class="space-y-1.5">
                            <Label for="app">pymiddleware app</Label>
                            <Input
                                id="app"
                                v-model="form.app"
                                placeholder="invoicehub"
                            />
                        </div>
                        <div class="space-y-1.5">
                            <Label>Kind</Label>
                            <Select v-model="form.kind">
                                <SelectTrigger class="w-full"><SelectValue /></SelectTrigger>
                                <SelectContent>
                                    <SelectItem value="implement">implement</SelectItem>
                                    <SelectItem value="explore">explore</SelectItem>
                                </SelectContent>
                            </Select>
                        </div>
                    </div>
                    <div class="space-y-1.5">
                        <Label for="flags">Claude flags (optional)</Label>
                        <Input
                            id="flags"
                            v-model="form.flags"
                            class="font-mono"
                            placeholder="--model opus --effort high"
                            autocomplete="off"
                            spellcheck="false"
                        />
                        <p
                            v-if="form.errors.flags"
                            class="text-destructive text-sm"
                        >
                            {{ form.errors.flags }}
                        </p>
                        <p class="text-muted-foreground text-xs">
                            Added to the agent's
                            <span class="font-mono">claude</span>
                            command, after the runner's own flags. Quotes group words. Not used for triage.
                        </p>
                    </div>
                    <Button
                        type="submit"
                        variant="default"
                        :disabled="form.processing"
                    >
                        {{ ticket ? 'Start agent' : 'Start run' }}
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
