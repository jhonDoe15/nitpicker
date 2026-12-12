export function f(xs: Row[], lines: string[], out: string[][]) { for (const x of xs) { out.push(lines.slice(x.from));
  } }