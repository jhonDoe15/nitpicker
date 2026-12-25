import https from "node:https";
export const get = (target) => https.get(target, (res) => res.resume());
