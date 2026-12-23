import { z } from 'zod';
const Flags = z.object({
  DEV: z.coerce.boolean(),
  PROD: z.coerce.boolean(),
  LIVE: z.coerce.boolean(),
});
const Port = z.object({ PORT: z.coerce.number(), DEBUG: z.coerce.boolean() });

export const vite = Flags.parse(import.meta.env);
export const single = z.coerce.boolean().parse(import.meta.env.SSR);
export const custom = z.coerce.boolean().parse(import.meta.env.VITE_LIVE);
export const length = z.coerce.boolean().parse(process.env.NAME.length);
export const only = Port.parse({ PORT: process.env.PORT });
export const all = Port.parse({ ...process.env });
export const supplied = Port.parse({ DEBUG: process.env.DEBUG });
export const state = Port.parse(state.searchParams);
export const query = z.coerce.boolean().parse(new URLSearchParams(location.search).get('open'));
export const entries = Port.parse(Object.fromEntries(new URLSearchParams(location.search)));
export function run(process: { env: Record<string, string> }) {
  return Port.parse(process.env);
}
export function each(raw: string) {
  for (const process of [{ env: raw }]) z.coerce.boolean().parse(process.env);
}
export const deep = z.coerce.boolean().parse(process.env.DEEP);
