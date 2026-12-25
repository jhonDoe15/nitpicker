const pick = (acc: O, x: O) => ({ ...x, ...acc }); export const f = (xs: O[]) => xs.map((x) => pick({}, x));
