import { js, old, ts, saveJs, saveOld, saveTs, producer } from './store';
import { labels } from './labels';
import { late } from './late';
declare const ids: string[];
export async function run(id: string) { const prisma = { order: labels }; return !!(await prisma.order.findFirst({ where: { id } })); }
