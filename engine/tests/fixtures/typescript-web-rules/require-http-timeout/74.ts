import superagent from "superagent";
export const get = async (url) => {
  const request = superagent.get(url);
  request.set("accept", "text/plain");
  return (await request).text;
};
