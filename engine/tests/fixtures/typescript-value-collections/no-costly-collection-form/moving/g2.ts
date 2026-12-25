const EXT = 'js,ts'.split(','); export const f = (xs: X[]) => xs.filter((x) => EXT.includes(x.ext));
