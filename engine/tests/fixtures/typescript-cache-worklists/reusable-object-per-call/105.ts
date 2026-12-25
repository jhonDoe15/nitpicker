import { z } from './geometry';
export const read = (body: unknown) => z.object({ id: 1 }).parse(body);
