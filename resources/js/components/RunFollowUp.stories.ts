import type { Meta, StoryObj } from '@storybook/vue3-vite';
import RunFollowUp from './RunFollowUp.vue';

const meta = { title: 'Runs/RunFollowUp', component: RunFollowUp } satisfies Meta<typeof RunFollowUp>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = { args: { runId: 9 } };
