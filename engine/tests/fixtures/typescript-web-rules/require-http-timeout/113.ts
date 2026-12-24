import https from "node:https";
export function get(url: Address) {
  https.get(url, (res) => res.resume());
}
