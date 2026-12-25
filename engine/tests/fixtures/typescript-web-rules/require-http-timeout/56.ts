import https from "node:https";
export const get = (url: string | URL) => https.get(url, (res) => res.resume());
