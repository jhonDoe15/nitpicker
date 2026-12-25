export function sync(store: Store, ids: string[]) { for (const id of ids) { reload(id); use(store.rows.find((r) => r.id === id)); } }
