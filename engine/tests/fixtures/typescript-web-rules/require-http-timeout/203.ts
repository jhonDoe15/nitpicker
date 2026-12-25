import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  const limit = (socket) => socket.setTimeout(ms); req.on("socket", limit);
  req.end();
}
