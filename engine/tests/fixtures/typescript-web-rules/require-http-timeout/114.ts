import https from "node:https";
export function get(unused: string) {
  https.get(address, (res) => res.resume());
}
