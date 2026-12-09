import { again, orderList } from './lists';
export async function page(id: string) { const a = await again(id); const b = await orderList(id); }