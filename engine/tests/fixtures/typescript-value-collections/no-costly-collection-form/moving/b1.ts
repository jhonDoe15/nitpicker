export async function sync(store: Store, ids: string[]) { for (const id of ids) { await save(id); use(store.rows.find((r) => r.id === id)); } }
