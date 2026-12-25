import { store, users } from './store';
export function all(ids: string[]) { for (const id of ids) { if (!new Set(users).has(id)) { users.push(id); } } }
