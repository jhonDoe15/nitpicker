import orders from './lists';
import forwarded from './forwarding';
export async function page(id: string) { const a = await orders(id); const b = await forwarded(id); }