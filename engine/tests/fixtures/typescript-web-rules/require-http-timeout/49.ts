import https, { type RequestOptions } from "node:https";
export const get = (options: RequestOptions) => https.get(options, (res) => res.resume());
