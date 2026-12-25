import superagent from "superagent";
export const get = async (url) => (await superagent.get(url).timeout(0)).text;
