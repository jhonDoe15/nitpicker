import { z } from 'zod';
export function register(router: Router) {
  const order = z.object({ id: z.string() });
  router.on('order', (body: unknown) => order.parse(body));
}
