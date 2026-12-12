import { container } from 'tsyringe';
export const x = Reflect.apply(container.resolve, container, ['a']);