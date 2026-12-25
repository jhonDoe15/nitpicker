import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  req.on("socket", (socket) => socket.setNoDelay());
  req.end();
}
