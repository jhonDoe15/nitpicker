export function f(xs: Row[], out: Report[]) { let lines: string[]; lines = []; for (const x of xs) { out.push({
  x, lines: [...lines] }); } }