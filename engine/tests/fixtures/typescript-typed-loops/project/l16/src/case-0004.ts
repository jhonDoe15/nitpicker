let page; for (let cursor = first; cursor; cursor = page.next) { page = await api.list({ cursor }); }
export {};
