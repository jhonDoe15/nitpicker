import { z } from 'zod';
export function read(body: unknown) {
  return z.object({ name: z.string().refine((name) => name !== 'root') }).parse(body);
}
