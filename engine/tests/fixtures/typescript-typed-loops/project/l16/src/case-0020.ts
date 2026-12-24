let page, next; for (let c = first; c; c = next) { try { page = await api.list({ c }); } catch { break; } next = page.next; }
export {};
