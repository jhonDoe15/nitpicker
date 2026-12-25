const step = (s: O, x: O) => ({ ...s, [x.id]: x }); export const byId = (xs: O[]) => xs.reduce(step, {});
