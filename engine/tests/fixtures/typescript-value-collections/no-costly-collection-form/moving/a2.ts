const CONFIG = { columns: [{ id: 'a', w: 1 }, { id: 'b', w: 2 }] };
export const widths = (cells: Cell[]) => cells.map((c) => CONFIG.columns.find((k) => k.id === c.col)?.w);
