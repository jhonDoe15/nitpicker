import { packageCache } from './cache.ts';
export async function releases(source: string, registry: string, name: string) {
  const key = `${registry}/${name}`;
  const known = await packageCache.get('releases', key);
  if (known) return known;
  const found = await load(source, registry, name);
  await packageCache.set('releases', key, found, 15);
  return found;
}
