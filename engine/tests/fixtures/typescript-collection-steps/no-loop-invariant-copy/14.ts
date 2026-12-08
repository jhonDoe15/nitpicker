export function f(xs: Row[], lines: string[], hooks: Hooks) { for (const x of xs) { hooks[x.id]([...lines]); } }
interface Hooks { [key: string]: (lines: string[]) => void }