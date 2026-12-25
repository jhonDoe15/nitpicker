
export const load = (pair: string[]) => Promise.all(pair.map((url) => fetch(url)));
