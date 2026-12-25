export function patch(n: S, p: S) { for (const [name, v] of Object.entries(p)) { if (name === 'content') { n.content = { ...n.content, ...v }; continue; } use(name, v); } }
