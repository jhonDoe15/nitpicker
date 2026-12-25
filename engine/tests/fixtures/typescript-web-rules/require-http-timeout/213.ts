import https from "node:https";
const read = (res) => res.resume();
let req;
export function send(url: string) {
  req = https.get(url, read);
}
export default function () {
  req.destroy();
}
