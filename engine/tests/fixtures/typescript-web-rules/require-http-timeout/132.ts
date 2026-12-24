import got from "got";
export const run = (url, more) => got(url, { timeout: { socket: 1000 }, signal: undefined });
