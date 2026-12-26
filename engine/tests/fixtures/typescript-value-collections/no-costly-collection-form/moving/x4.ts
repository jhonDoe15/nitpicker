export function f(as: A[], bs: B[]) { for (const a of as) { for (const b of bs) { if (a.ok !== b.ok) continue; pair(a, b); } } }
