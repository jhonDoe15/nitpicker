import { z } from 'zod';
export function Order({ body }: Props) { const order = z.object({ id: z.string() }).parse(body); return <b>{order.id}</b>; }
