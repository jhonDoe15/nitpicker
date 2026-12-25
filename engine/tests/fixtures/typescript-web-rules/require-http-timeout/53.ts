import https from "node:https";
export const get = (url: string) => {
  const request = https.get(url, (res) => res.resume());
  request.setTimeout(5000, () => request.destroy());
  return request;
};
