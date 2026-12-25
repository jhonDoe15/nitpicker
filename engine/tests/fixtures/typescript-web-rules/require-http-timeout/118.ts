import got from "got";
export const run = (url, more) => got(url, { timeout: undefined, signal: more });
