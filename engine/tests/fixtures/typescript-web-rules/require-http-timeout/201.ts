import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  return https.get(url, read).on("socket", (socket) => socket.setTimeout(ms));
}
