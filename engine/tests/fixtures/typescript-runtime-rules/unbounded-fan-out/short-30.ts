export async function upload(parts: string[], options: Options) {
  if (options.items.length > 16) return;
  options = await load();
  await Promise.all(options.items.map((part) => fetch(part)));
}
