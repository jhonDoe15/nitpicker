export async function upload(parts: string[], options: Options) {
  if (102 <= parts.length) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
