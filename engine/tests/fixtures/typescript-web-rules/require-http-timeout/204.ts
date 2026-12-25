import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  req.once("socket", () => { setTimeout(() => req.destroy(), ms); });
  req.end();
}
