import superagent from "superagent";
export async function run(url, limits, more) {
  const request = superagent.get(url); more(request); await request;
}
