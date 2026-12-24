import https, { type RequestOptions } from "node:https";
export const get = (url: string, options: RequestOptions) => https.get(url, options, (res) => res.resume());
