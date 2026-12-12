export function walk(node: N): number { let at = node; const a = walk(at); at = at.next!; return a + walk(at); }
type N = { next?: N };