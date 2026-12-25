import https from "node:https";
export function get(url: string = "https://api.test") {
  https.get(url, (res) => res.resume());
}
