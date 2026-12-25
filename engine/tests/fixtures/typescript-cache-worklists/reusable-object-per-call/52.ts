let limit = 1;
export const raise = () => { limit += 1; };
import { z } from 'zod';
export function read(body: unknown) { return z.object({ count: z.number().max(limit) }).parse(body); }
