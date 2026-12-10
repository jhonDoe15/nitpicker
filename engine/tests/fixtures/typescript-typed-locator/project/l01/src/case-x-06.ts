import { container } from 'tsyringe';
export type R = typeof container.resolve;
export const read = container.resolve;
export const boundRead = container.resolve.bind(container);
export const called = container.resolve.call(container, 'a');
