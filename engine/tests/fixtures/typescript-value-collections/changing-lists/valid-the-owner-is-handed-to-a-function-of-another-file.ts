import { refresh } from './refresh';
export async function all(state: State, ids: string[]) { for (const id of ids) { if (!new Set(state.users).has(id)) { await refresh(state, id); } } }
