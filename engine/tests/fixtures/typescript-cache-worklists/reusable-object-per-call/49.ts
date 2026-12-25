import { z } from 'zod';
export function read(body: unknown) { return z.object({ at: z.date().max(new Date()) }).parse(body); }
