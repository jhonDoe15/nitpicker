import superagent from "superagent";
export const get = (url, done) => {
  superagent.get(url).end(done);
};
