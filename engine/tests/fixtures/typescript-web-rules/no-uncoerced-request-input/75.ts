import { z } from 'zod';
import { createEnv } from './env';
import { env } from './config';

const Flags = z.object({ DEBUG: z.coerce.boolean() });
export const own = createEnv({ server: { DEBUG: z.coerce.boolean() } });
export const imported = Flags.parse(env);
export const literal = Flags.parse({ DEBUG: false });
export const mixed = Flags.parse({ ...process.env, DEBUG: true });
export const compared = Flags.parse(process.env.DEBUG === 'true');
export const caught = z.object({ DEBUG: z.coerce.boolean().catch(false) }).parse(process.env);
export const load = (body) => Flags.parse(body);
export const form = (formData) => Flags.parse(Object.fromEntries(formData));
export const shadowed = (process) => Flags.parse(process.env);
