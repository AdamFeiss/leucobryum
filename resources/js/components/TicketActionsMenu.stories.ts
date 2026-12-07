import type { Meta, StoryObj } from '@storybook/vue3-vite';
import TicketActionsMenu from './TicketActionsMenu.vue';

const meta = { title: 'Inbox/TicketActionsMenu', component: TicketActionsMenu } satisfies Meta<
    typeof TicketActionsMenu
>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Closed: Story = { args: { label: 'AUGDEV-123' } };
