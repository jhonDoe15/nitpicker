for (let c = first; ; c = c?.trim()) { const res = await api.list({ c }); c = res.next; if (!c) break; }
export {};
