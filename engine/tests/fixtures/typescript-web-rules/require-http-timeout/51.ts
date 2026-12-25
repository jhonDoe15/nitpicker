import https, { type RequestOptions } from "node:https";
export const get = (target: string | RequestOptions) => https.get(target, (res) => res.resume());
