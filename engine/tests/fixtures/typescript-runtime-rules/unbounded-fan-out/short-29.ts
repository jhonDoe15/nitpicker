export async function upload(parts: string[], options: Options) {
  if (parts.length > 16) return;
  ({ parts } = await load());
  await Promise.all(parts.map((part) => fetch(part)));
}
