import { z } from 'zod';
const order = z.object({ id: z.string() });
export const read = (body: unknown) => order.parse(body);
