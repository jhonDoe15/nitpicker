import https from "node:https";
export const get = (url: URL) => https.get(url, (res) => res.resume());
