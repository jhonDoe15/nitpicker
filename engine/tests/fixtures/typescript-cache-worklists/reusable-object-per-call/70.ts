import { useState } from 'react';
import { z } from 'zod';
export function useOrder(body: unknown) {
  const order = z.object({ id: z.string() });
  return order.parse(body) as z.infer<typeof order>;
}
