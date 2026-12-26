export async function upload(parts: string[], options: Options) {
  if (parts.length > options.most) return;
  log(parts);
  await Promise.all(parts.map((part) => fetch(part)));
}
