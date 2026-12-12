export function f(xs: Row[], lines: string[], out: Report[], hooks: Hooks) { for (const x of xs) { hooks[x.id](x);
  out.push({ x, lines: [...lines] }); } }
interface Hooks { [key: string]: (x: Row) => void }