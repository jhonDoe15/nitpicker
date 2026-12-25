
export const load = (pair: readonly [string, string?]) => Promise.all(pair.map((url) => fetch(url)));
