export function f(xs: Row[], out: Report[]) { let lines: string[] = []; for (const x of xs) { lines = x.lines;
  out.push({ x, lines: [...lines] }); } }