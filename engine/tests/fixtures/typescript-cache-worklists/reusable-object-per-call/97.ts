import { z } from 'zod';
export function read(body: unknown, limit: number) {
  return z.object({ count: z.number().max(limit) }).parse(body);
}
