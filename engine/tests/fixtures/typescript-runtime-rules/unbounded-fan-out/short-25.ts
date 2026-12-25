export async function upload(parts: string[], options: Options) {
  const most = 500;
  if (parts.length > most) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
