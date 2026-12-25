import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.get(url, (res) => { setTimeout(() => req.destroy(), ms); });
}
