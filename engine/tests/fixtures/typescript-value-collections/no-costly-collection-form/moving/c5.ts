export const f = (xs: X[], us: U[]) => xs.map((x) => { switch (x.kind) { case 'a': return us.find((u) => u.id === x.id); default: return null; } });
