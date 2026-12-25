export async function all(get: Get) { let tags: T[] = []; for (let page = 1; page < 10000; page++) { const r = await get(page); tags = [...tags, ...r.items]; if (!r.more) break; } return tags; }
