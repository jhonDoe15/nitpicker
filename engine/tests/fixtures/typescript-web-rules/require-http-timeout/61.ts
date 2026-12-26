import got from "got";
export const get = (url) => got(url, { timeout: 5000 });
