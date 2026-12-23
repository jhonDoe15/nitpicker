import { z } from 'zod';
import { env as processEnv } from 'node:process';

const raw = process.env;
export const fromImport = z.object({ A: z.coerce.boolean() }).parse(processEnv);
export const fromAlias = z.object({ B: z.coerce.boolean().default(true) }).parse(raw);
export const spread = z.object({ C: z.coerce.boolean() }).parse({ ...process.env });
export const mapped = z.object({ D: z.coerce.boolean() }).parse({ D: process.env.D ?? 'false' });
export const single = z.coerce.boolean().parse(process.env['E']);
export const named = z.coerce.boolean().parse(processEnv.F);
