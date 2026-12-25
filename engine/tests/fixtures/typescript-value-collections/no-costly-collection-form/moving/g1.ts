const TABS = [{ id: 'a' }, { id: 'b' }];
export const f = (xs: X[]) => xs.filter((x) => TABS.map((t) => t.id).includes(x.tab));
