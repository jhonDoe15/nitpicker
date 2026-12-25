import { z } from 'zod';
export function read(body: unknown) { return z.object({ at: z.number().max(Date.now()) }).parse(body); }
