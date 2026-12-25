import superagent from "superagent";
export async function run(url, limits, more) {
  await superagent.head(url).timeout({ response: 0 });
}
