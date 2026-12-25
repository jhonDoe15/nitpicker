const STATES = { open: { id: 'o', label: 'Open' }, paid: { id: 'p', label: 'Paid' } } as const;
export const labels = (orders: Order[]) => orders.map((o) => Object.values(STATES).find((s) => s.id === o.state)?.label);
