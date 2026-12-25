import https from "node:https";
export function get({ url }: { url: string }) {
  https.get(url, (res) => res.resume());
}
