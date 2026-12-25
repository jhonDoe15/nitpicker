import { z } from 'zod';
export function orderSchema() { return z.object({ id: z.string() }); }
