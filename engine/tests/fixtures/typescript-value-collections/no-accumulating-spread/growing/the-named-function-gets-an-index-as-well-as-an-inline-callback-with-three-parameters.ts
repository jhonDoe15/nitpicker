const add = (all: Row[], row: Row, index: number) => [...all, { ...row, index }];
export const rows = (list: Row[]) => list.reduce(add, []);
