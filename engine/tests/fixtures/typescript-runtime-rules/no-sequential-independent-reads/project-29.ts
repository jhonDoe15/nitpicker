import { profile } from './lists';
import fromDefault from './defaults';
export async function page(id: string) { const a = await profile(id); const b = await fromDefault(id); }