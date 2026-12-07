import type { Meta, StoryObj } from '@storybook/vue3-vite';
import StateBadge from './StateBadge.vue';

const meta = { title: 'Runs/StateBadge', component: StateBadge } satisfies Meta<typeof StateBadge>;
export default meta;
type Story = StoryObj<typeof meta>;

const mr = (state: string) => ({
    branch: 'feature/AUGDEV-1',
    pushed_at: '2026-12-07T10:00:00Z',
    mr: { iid: 281, title: 'x', state, web_url: '', source_branch: 'feature/AUGDEV-1' },
});

export const Running: Story = { args: { state: 'running' } };
export const WaitingInput: Story = { args: { state: 'waiting_input' } };
export const Completed: Story = { args: { state: 'completed' } };
export const Failed: Story = { args: { state: 'failed' } };
export const Stalled: Story = { args: { state: 'running', stalled: true } };
export const Pushed: Story = {
    args: { state: 'completed', existing: { branch: 'b', pushed_at: '2026-12-07T10:00:00Z', mr: null } },
};
export const MergeRequestOpen: Story = { args: { state: 'completed', existing: mr('opened') } };
export const MergeRequestMerged: Story = { args: { state: 'completed', existing: mr('merged') } };
export const MergeRequestClosed: Story = { args: { state: 'failed', existing: mr('closed') } };
