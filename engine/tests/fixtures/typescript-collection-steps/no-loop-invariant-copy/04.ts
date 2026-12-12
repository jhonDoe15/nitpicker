export function f(xs: Row[], lines: string[], out: Report[]) { for (const x of xs) { lines.push(x.id); out.push({
  x, lines: [...lines] }); } }