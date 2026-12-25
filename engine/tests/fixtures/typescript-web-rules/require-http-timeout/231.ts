import https from "node:https";
const read = (res) => res.resume();
export function send(url: string) {
  this.req = https.get(url, read);
}
