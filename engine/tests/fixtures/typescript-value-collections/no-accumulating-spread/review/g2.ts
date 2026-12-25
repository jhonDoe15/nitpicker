const fold = (s: State, e: Ev) => ({ ...s, open: true, ...(e.name !== undefined && { name: e.name }) }); export const state = (es: Ev[]) => es.reduce(fold, start);
