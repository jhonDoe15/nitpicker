import superagent from "superagent";
export const get = async (url) => {
  const request = superagent.get(url);
  request.timeout(5000);
  return (await request).text;
};
