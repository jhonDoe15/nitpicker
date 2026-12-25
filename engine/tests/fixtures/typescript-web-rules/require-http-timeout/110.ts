import superagent from "superagent";
export async function run(url, limits, more) {
  await superagent.agent().get(url);
}
