import { z } from 'zod';
export async function create(request: Request) {
  return z.object({ id: z.string(), count: z.number().int() }).parse(await request.json());
}
