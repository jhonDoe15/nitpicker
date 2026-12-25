import { store, users } from './store';
export function all(ids: string[]) { for (const id of ids) { if (!new Set(store.items).has(id)) { store.items.push(id); } } }
