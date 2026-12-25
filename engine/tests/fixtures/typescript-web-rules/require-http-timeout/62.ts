import got from "got";
export const get = (url, limits) => got(url, { timeout: { connect: 1000, ...limits } });
