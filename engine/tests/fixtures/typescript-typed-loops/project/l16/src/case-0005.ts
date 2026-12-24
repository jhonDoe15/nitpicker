let page, next; for (let cursor = first; cursor; cursor = next) { page = await api.list({ cursor }); next = page.next; }
export {};
