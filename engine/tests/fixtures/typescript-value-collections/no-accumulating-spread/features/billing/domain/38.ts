export const byId = (xs: readonly Row[]) =>
  xs.reduce((acc, x) => ({ ...acc, [x.id]: x }), {});