import superagent from "superagent";
export const start = (url) => superagent.get(url).set("accept", "text/plain");
