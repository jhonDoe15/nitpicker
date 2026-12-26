import { useEffect } from 'react';
import { z } from 'zod';
export function useOrder(body: unknown) {
  useEffect(() => { send(z.object({ id: z.string() }).parse(body)); }, []);
}
