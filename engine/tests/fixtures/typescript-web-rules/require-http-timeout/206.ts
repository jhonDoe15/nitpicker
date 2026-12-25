import https from "node:https";
const read = (res) => res.resume();
export function send(url: string, ms, signal) {
  const req = https.request(url, read);
  const stop = () => { req.destroy(new Error("late")); }; signal.addEventListener("abort", stop);
  req.end();
}
