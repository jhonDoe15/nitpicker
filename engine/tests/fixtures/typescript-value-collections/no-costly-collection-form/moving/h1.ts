export const f = (xs: X[], big: boolean) => { const cols = big ? [{ id: 'a' }, { id: 'b' }] : [{ id: 'a' }]; return xs.map((x) => cols.find((c) => c.id === x.id)); };
