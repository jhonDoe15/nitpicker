import { js, old, ts, saveJs, saveOld, saveTs, producer } from './store';
import { labels } from './labels';
import { late } from './late';
declare const ids: string[];
export async function run(id: string) { await old.$transaction(async (tx) => { await tx.order.create({ data: { id } }); await producer.send({ topic: 'o', messages: [id] }); }); }
