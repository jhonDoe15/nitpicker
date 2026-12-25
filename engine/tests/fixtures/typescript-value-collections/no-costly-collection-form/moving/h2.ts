export const f = (xs: X[], cols = [{ id: 'a' }]) => xs.map((x) => cols.find((c) => c.id === x.id));
