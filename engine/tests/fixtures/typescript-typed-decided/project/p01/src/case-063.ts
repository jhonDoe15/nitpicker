export function f(items: string[], k: number) { switch (k) { case 1: return k === 1 && items.length >= 0 ? 1 : 0; default: return items.length < 0 ? 2 : 3; } }
