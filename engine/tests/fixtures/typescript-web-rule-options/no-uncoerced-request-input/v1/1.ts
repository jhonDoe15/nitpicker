import { z } from 'zod';

export const env = z.object({ DEBUG: z.coerce.boolean(), PORT: z.number() }).parse(process.env);

export const list = (req) => z.object({ page: z.number(), all: z.coerce.boolean() }).parse(req.query);
