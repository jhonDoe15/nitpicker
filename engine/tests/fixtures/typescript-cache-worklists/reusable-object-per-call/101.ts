import { z } from 'zod';
export const node = z.object({ children: z.lazy(() => z.array(z.object({ id: z.string() }))) });
