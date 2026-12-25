import superagent from "superagent";
export async function run(url, limits, more) {
  await superagent.del(url).timeout({});
}
