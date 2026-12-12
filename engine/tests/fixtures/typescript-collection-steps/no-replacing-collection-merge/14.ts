export function f(part: Map<string, string[]>, all: Map<string, string[]>) { let key = ""; let values: string[] = [];
  for ([key, values] of part) all.set(key, values); }