import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  req.on("error", read).on("socket", (socket) => { socket.setTimeout(ms); });
  req.end();
}
