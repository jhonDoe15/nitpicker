import superagent from "superagent";
export const get = async (url) => (await superagent.get(url).timeout({ response: 5000 })).text;
