import { SCALED } from './short-regions';
export async function upload(parts: string[]) {
  if (parts.length > SCALED) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
