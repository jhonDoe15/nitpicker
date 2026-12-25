import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  function stop() { req.abort(); } req.on("error", stop); setTimeout(stop, ms);
  req.end();
}
