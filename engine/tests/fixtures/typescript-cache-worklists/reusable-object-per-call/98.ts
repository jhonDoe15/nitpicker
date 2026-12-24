import { z } from 'zod';
export function read(body: unknown, taken: Set<string>) {
  return z.object({ name: z.string().refine((name) => !taken.has(name)) }).parse(body);
}
