export async function upload(parts: string[], options: Options) {
  if (parts.length > 16 && strict) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
