export async function upload(parts: string[], groups: string[][]) {
  if (parts.length > 16) return;
  for (const parts of groups) {
    await Promise.all(parts.map((part) => fetch(part)));
  }
}
