import { container } from 'tsyringe';
let resolve: unknown;
({ resolve } = container);
export const r = resolve;