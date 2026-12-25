import superagent from "superagent";
export const get = async (url) => (await superagent.get(url).set("accept", "text/plain")).text;
