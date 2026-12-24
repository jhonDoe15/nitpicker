import { z } from 'zod';
export const read = (bodies: unknown[]) => bodies.map((body) => z.object({ id: z.string() }).parse(body));
