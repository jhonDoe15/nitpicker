
export const load = (pair: [string, ...string[]]) => Promise.all(pair.map((url) => fetch(url)));
