export function f(xs: Row[], out: Report[]) { const lines = ["a", "b"]; for (const x of xs) { out.push({
  x, lines: [...lines] }); } }