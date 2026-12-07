<script setup lang="ts">
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useForm } from '@inertiajs/vue3';
import { KeyRound } from '@lucide/vue';

// Credentials have their own form and their own confirmation: the token is write-only, and changing it needs the word.
const props = defineProps<{ kind: string; label: string; tokenSet: boolean; confirmWord: string }>();

const form = useForm({ token: '', confirm: '' });
const submit = () =>
    form.post(`/connectors/${props.kind}/token`, {
        preserveScroll: true,
        onSuccess: () => form.reset(),
    });
</script>

<template>
    <form
        class="space-y-3 rounded-lg border border-dashed p-4"
        @submit.prevent="submit"
    >
        <Alert>
            <KeyRound />
            <AlertTitle>{{ label }}</AlertTitle>
            <AlertDescription>
                {{
                    tokenSet
                        ? 'A token is stored, encrypted. It is never shown again.'
                        : 'No token stored yet. The runner uses the environment or the login of the tool.'
                }}
            </AlertDescription>
        </Alert>
        <div class="space-y-1.5">
            <Label :for="`${kind}-token`">{{ tokenSet ? 'New token' : 'Token' }}</Label>
            <Input
                :id="`${kind}-token`"
                v-model="form.token"
                type="password"
                autocomplete="off"
            />
        </div>
        <div class="space-y-1.5">
            <Label :for="`${kind}-confirm`">Type "{{ confirmWord }}" to confirm</Label>
            <Input
                :id="`${kind}-confirm`"
                v-model="form.confirm"
                autocomplete="off"
            />
        </div>
        <p
            v-if="form.errors.confirm || form.errors.token"
            class="text-destructive text-sm"
        >
            {{ form.errors.confirm || form.errors.token }}
        </p>
        <Button
            type="submit"
            variant="destructive"
            :disabled="form.processing || !form.token || !form.confirm"
        >
            {{ tokenSet ? 'Replace token' : 'Save token' }}
        </Button>
    </form>
</template>
