import { z } from 'zod';
export function read(body: unknown, t: Translate) {
  return z.object({ name: z.string().min(1, t('name.missing')) }).parse(body);
}
