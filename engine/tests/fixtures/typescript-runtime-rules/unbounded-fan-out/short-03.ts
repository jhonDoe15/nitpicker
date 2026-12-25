export async function upload(parts: string[], options: Options) {
  if (parts.length > 16) throw new Error('too many');
  await Promise.all(parts.map((part) => fetch(part)));
}
