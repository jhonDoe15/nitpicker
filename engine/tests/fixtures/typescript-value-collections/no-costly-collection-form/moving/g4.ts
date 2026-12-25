const TABS = ['a', 'b'];
export const f = (rows: Row[]) => TABS.filter((t) => on(t)).map((t) => rows.find((r) => r.id === t));
