import got from "got";
export const run = (url) => got(url, { timeout: { connect: 100, socket: 1000 } });
