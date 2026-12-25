import got from "got";
export const get = (url) => got(url, { timeout: { response: 5000 } });
