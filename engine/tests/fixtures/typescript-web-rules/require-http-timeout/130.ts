import https from "node:https";
export function get(path: string) {
  https.get(new URL(path), (res) => res.resume());
}
