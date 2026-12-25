export function f(xs: X[], us: U[]) { for (const x of xs) { switch (x.kind) { case 'a': use(us.find((u) => u.id === x.id)); break; default: } } }
