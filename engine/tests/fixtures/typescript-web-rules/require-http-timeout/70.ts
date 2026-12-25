import superagent from "superagent";
export const get = async (url) => (await limited(superagent.get(url))).text;
