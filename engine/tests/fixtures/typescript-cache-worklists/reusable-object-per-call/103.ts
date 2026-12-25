import { z } from 'zod';
export const email = (value: unknown) => z.string().email().safeParse(value).success;
