export function f(xs: Row[], lines: string[], out: Report[]) { for (const x of xs) { out.push({
  x, lines: [...lines, x.id] }); } }