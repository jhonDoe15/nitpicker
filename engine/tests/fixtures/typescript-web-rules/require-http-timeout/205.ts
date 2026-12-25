import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  const timer = setTimeout(() => req.destroy(), ms); req.on("close", () => clearTimeout(timer));
  req.end();
}
