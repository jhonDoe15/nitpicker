import { container } from 'tsyringe';
let resolve: unknown; let g: unknown;
({ resolve } = container);
({ resolve: g } = container);
({ resolve = 1 as any } = container);
({ a: { resolve } } = { a: container });
[{ resolve }] = [container];
export const x = [resolve, g];
