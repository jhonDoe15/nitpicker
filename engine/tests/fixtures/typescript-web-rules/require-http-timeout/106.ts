import superagent from "superagent";
export async function run(url, limits, more) {
  const request = superagent.get(url); if (more) request.timeout(5); await request;
}
