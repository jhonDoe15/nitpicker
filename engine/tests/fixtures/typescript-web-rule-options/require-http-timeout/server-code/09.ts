import { writeFile } from "node:fs/promises";
export async function save(url, file) {
  const answer = await fetch(url);
  await writeFile(file, await answer.text());
}
