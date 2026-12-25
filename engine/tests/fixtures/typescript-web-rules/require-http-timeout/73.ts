import superagent from "superagent";
export const post = async (url, body) => {
  await superagent.post(url).send(body);
};
