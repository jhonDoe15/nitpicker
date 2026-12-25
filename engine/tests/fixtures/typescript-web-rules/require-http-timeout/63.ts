import got from "got";
export const get = (url) => got(url, { timeout: { connect: 1000 } });
