export async function upload(parts: string[], more: string[]) {
  if (parts.length > 16) {
    return;
  } else {
    parts.push(...more);
  }
  await Promise.all(parts.map((part) => fetch(part)));
}
