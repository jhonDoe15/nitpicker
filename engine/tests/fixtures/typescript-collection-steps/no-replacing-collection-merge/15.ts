export function f(all: Map<string, string[]>, key: string, values: string[]) { let n = 0;
  while (n < 3) { all.set(key, values); n += 1; } }