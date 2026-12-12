export function f(items: number[], k: number) { switch (k) { case 1: items.push(1); return items.length > 1 ? 1 : 0; default: return 0; } }
