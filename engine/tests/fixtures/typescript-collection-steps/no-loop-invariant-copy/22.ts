export function f(xs: Row[], lines: string[], out: Record<string, string[]>) { for (const x of xs) {
  out[x.id] = Array.from(lines); } }