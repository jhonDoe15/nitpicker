export async function upload(parts: string[], options: Options) {
  const check = () => { if (parts.length > 16) return; };
  await Promise.all(parts.map((part) => fetch(part)));
}
