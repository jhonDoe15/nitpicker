export function f(as: A[], bs: B[]) { for (const a of as) { for (const b of bs) { if (a.id !== b.id) { compare(a, b); } } } }
