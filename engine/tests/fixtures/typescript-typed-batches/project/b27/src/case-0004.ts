import { js, old, ts, saveJs, saveOld, saveTs, producer } from './store';
import { labels } from './labels';
import { late } from './late';
declare const ids: string[];
export async function run(id: string) { for (const each of ids) { const order = await old.order.findUnique({ where: { id: each } }); if (order) { console.log(order.id); } } }
