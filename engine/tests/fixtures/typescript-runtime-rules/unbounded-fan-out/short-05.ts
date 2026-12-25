export async function upload(parts: string[], options: Options) {
  if (16 < parts.length) return;
  await Promise.all(parts.filter(Boolean).map((part) => fetch(part)));
}
