export async function upload(parts: string[], options: Options) {
  if (!parts || parts.length >= MOST) { return; }
  await Promise.all(parts.map((part) => fetch(part)));
}
