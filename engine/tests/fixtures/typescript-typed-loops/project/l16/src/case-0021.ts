let n; for (let c = first; c; c = n) { const { next } = await api.list({ c }); n = next; }
export {};
