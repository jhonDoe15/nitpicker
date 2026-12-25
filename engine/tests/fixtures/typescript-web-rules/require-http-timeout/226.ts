import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const seen = () => { req.destroy(); }; const req = https.get(url, seen);
}
