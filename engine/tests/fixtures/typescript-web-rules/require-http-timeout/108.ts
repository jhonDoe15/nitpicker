import superagent from "superagent";
export async function run(url, limits, more) {
  superagent.get(url);
}
