export function f(xs: Row[], lines: string[], out: Report[]) { for (const x of xs) { const copy = [...lines];
  copy.push(x.id); out.push({ x, copy }); } }