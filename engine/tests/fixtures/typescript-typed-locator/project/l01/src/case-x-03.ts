import { container } from 'tsyringe';
export const { resolve = 1 as any, resolveAll: all = 2 as any } = container;
export const [{ resolve: nested }] = [container];
