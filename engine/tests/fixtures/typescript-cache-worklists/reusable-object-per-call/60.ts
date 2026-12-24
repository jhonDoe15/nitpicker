import { z } from 'zod';
export function read(body: unknown) { return z.object({ id: z.string() }).parse(body); }
