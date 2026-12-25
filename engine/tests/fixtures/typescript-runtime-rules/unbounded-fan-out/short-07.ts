export async function upload(parts: string[], options: Options) {
  if (parts.length > 100) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
