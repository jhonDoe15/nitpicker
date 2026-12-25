import { FEW } from './short-regions';
export async function upload(parts: string[]) {
  if (parts.length > FEW) return;
  await Promise.all(parts.map((part) => fetch(part)));
}
