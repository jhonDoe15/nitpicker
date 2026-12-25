import superagent from "superagent";
export async function run(url, limits, more) {
  await (superagent.get(url) as Promise<unknown>);
}
