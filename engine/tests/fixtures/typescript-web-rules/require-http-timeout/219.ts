import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  const again = () => { req.destroy(); again(); }; req.on("response", again);
  req.end();
}
