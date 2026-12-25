import got from "got";
export const run = (url, more) => got(url, { timeout: { lookup: 100, send: 1000 }, signal: undefined });
