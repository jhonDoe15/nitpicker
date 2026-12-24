import { z } from 'zod';
export function read(bodies: unknown[]) {
  for (const body of bodies) print(z.object({ id: z.string() }).parse(body));
}
