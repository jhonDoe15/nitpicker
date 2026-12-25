import superagent from "superagent";
export async function run(url, limits, more) {
  return superagent.get(url).then((answer) => answer.body);
}
