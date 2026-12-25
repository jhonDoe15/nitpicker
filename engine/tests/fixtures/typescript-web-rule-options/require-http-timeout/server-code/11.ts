import "server-only";
export async function load(url) {
  return fetch(url);
}
