export function f(xs: Row[], cfg: { opts: object }) { for (const x of xs) { use({ opts: { ...cfg.opts }, x }); } }
declare function use(o: object): void;