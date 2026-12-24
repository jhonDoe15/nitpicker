import { useMemo } from 'react';
import { z } from 'zod';
export const useOrder = (body: unknown) => useMemo(() => [1].concat(body).map(() => z.object({ id: z.string() }).parse(body)), [body]);
