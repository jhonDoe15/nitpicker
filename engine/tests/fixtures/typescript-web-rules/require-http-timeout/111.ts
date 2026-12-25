import https from "node:https";
export function get(url: string | undefined) {
  https.get(url, (res) => res.resume());
}
