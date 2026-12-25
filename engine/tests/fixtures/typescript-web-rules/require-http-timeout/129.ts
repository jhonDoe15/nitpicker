import https from "node:https";
export function get(path: string) {
  const url: URL = make(path); https.get(url, () => {});
}
