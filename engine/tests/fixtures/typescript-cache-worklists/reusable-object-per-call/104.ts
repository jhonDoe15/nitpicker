import { useMemo } from 'react';
import { z } from 'zod';
export function useOrder(body: unknown) {
  const order = useMemo(() => z.object({ id: z.string() }), []);
  return order.parse(body);
}
