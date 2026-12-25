import https from "node:https";
export function get(url: string) {
  https.get(url, { timeout: 5000 }, (res) => res.resume());
}
