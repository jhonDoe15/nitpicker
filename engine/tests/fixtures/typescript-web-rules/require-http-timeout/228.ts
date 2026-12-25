import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  more.req = https.get(url, read); more.req.setTimeout(ms);
}
