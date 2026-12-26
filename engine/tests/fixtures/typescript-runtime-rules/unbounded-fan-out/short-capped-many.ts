import { MANY } from './short-regions';
export async function upload(parts: string[]) {
  if (parts.length > MANY) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
