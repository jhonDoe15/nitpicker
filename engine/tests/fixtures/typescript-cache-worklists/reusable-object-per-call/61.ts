import { z } from 'zod';
const read = (body: unknown) => z.object({ id: z.string() }).parse(body);
export const load = (body: unknown) => read(body);
