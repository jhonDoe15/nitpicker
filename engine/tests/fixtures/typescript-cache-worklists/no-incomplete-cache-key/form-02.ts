import { packageCache } from './cache.ts';
export async function releases(source: Source, registry: string, name: string) {
  const namespace = `releases-${source.id}`;
  const key = keyOf(registry, name);
  const known = await packageCache.get(namespace, key);
  if (known) return known;
  const found = await source.load(registry, name);
  await packageCache.set(namespace, key, found, 15);
  return found;
}
