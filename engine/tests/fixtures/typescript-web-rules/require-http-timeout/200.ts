import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  let req; req = https.get(url, read); req.setTimeout(ms, () => req.destroy());
}
