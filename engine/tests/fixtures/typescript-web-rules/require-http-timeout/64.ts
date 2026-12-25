import got from "got";
export const get = (url) =>
  got(url, { timeout: { lookup: 100, connect: 1000, secureConnect: 1000, send: 1000 } });
