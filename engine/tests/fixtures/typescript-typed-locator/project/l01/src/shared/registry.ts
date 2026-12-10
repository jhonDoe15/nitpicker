import { container } from 'tsyringe';
export const registerMailer = () => container.register('a', { useFactory: (c) => c.resolve('b') });
