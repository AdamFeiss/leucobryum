import type { Meta, StoryObj } from '@storybook/vue3-vite';
import RunEditForm from './RunEditForm.vue';

const meta = { title: 'Runs/RunEditForm', component: RunEditForm } satisfies Meta<typeof RunEditForm>;
export default meta;
type Story = StoryObj<typeof meta>;

export const WithRepository: Story = {
    args: {
        run: {
            id: 7,
            prompt: 'Fix the invoice export.',
            triage: { repo: '/home/me/gitlab/invoicehub', kind: 'implement', app: 'invoicehub', plan: '' },
            worktree_path: null,
            flags: '--model opus --effort high',
        },
    },
};

export const WithoutTriage: Story = {
    args: { run: { id: 8, prompt: 'Look into the slow dashboard.', triage: null, worktree_path: null, flags: null } },
};
