import https from "node:https";
export const status = (url: string) =>
  new Promise((resolve, reject) => {
    https
      .get(url, (res) => {
        res.resume();
        resolve(res.statusCode);
      })
      .on("error", reject);
  });
