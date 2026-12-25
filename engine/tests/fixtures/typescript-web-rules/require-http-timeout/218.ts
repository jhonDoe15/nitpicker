import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  const fail = () => { req.destroy(); }; req.on("error", () => fail());
  req.end();
}
