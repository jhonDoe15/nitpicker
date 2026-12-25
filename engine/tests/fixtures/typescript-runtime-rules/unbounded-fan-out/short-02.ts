type Pair = [string, string];
export const load = (pair: Pair) => Promise.all(pair.map((url) => fetch(url)));
