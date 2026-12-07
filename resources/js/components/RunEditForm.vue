<script setup lang="ts">
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import type { Run } from '@/types';
import { useForm } from '@inertiajs/vue3';

const props = defineProps<{ run: Pick<Run, 'id' | 'prompt' | 'triage' | 'worktree_path' | 'flags'> }>();
const emit = defineEmits<{ done: []; cancel: [] }>();

const form = useForm({
    prompt: props.run.prompt,
    repo: props.run.triage?.repo ?? '',
    app: props.run.triage?.app ?? '',
    kind: props.run.triage?.kind ?? 'implement',
    flags: props.run.flags ?? '',
    restart: false,
});

const save = (restart: boolean) => {
    form.restart = restart;
    form.post(`/runs/${props.run.id}/update`, { preserveScroll: true, onSuccess: () => emit('done') });
};
</script>

<template>
    <form
        class="space-y-4 rounded border p-4"
        @submit.prevent="save(false)"
    >
        <div class="space-y-1.5">
            <Label for="edit-prompt">Prompt</Label>
            <Textarea
                id="edit-prompt"
                v-model="form.prompt"
                rows="6"
                required
            />
            <p
                v-if="form.errors.prompt"
                class="text-destructive text-sm"
            >
                {{ form.errors.prompt }}
            </p>
        </div>
        <div class="grid grid-cols-3 gap-3">
            <div class="space-y-1.5">
                <Label for="edit-repo">Repository</Label>
                <Input
                    id="edit-repo"
                    v-model="form.repo"
                    placeholder="invoicehub"
                />
                <p
                    v-if="form.errors.repo"
                    class="text-destructive text-sm"
                >
                    {{ form.errors.repo }}
                </p>
            </div>
            <div class="space-y-1.5">
                <Label for="edit-app">pymiddleware app</Label>
                <Input
                    id="edit-app"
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
            <Label for="edit-flags">Claude flags (optional)</Label>
            <Input
                id="edit-flags"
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
        </div>
        <p class="text-muted-foreground text-sm">Leave the repository empty to let the agent pick one.</p>
        <div class="flex gap-2">
            <Button
                type="submit"
                variant="outline"
                :disabled="form.processing"
            >
                Save
            </Button>
            <Button
                type="button"
                variant="default"
                :disabled="form.processing"
                @click="save(true)"
            >
                Save &amp; retry
            </Button>
            <Button
                type="button"
                variant="ghost"
                @click="emit('cancel')"
            >
                Cancel
            </Button>
        </div>
    </form>
</template>
