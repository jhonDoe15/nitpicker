import { z } from 'zod';
const Env = z.object({ DEBUG: z.coerce.boolean(), PORT: z.number() });

export const env = Env.parse(process.env);
export const meta = Env.safeParse(import.meta.env);
export const bun = Env.parse(Bun.env);
export const config = z.object({ DEBUG: z.boolean() }).parse(process.env);
