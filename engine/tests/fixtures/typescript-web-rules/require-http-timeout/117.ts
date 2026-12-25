import got from "got";
export const run = (url, more) => got(url, { timeout: { connect: 1000 }, signal: more });
