import https from "node:https";
export const get = (path: string) => {
  const url = new URL(path, "https://api.test");
  return https.get(url, (res) => res.resume());
};
