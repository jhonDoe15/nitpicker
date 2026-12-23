import { z } from 'zod';
export function load(url, searchParams) {
  const all = z.object({ all: z.coerce.boolean() }).parse(Object.fromEntries(url.searchParams));
  const one = z.coerce.boolean().parse(searchParams.get('open'));
  const built = z.object({ x: z.coerce.boolean() }).parse(Object.fromEntries(new URLSearchParams(url.search)));
  const entries = z.object({ y: z.coerce.boolean() }).parse(Object.fromEntries(url.searchParams.entries()));
  return [all, one, built, entries];
}
