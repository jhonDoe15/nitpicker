import { FIXED } from './short-regions';
export async function upload(parts: string[]) {
  if (parts.length > FIXED) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
