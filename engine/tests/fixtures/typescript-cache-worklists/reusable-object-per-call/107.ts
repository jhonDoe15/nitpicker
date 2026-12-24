import { z } from 'zod';
export function read(body: unknown) {
  const order = z.object({ id: z.string() }).strict();
  const result = order.safeParse(body);
  return result.success ? result.data : undefined;
}
