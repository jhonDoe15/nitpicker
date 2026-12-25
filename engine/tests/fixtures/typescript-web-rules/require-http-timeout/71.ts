export const get = async (superagent, url) => (await superagent.get(url)).text;
