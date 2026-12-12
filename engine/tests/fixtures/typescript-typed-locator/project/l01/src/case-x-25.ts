import { container } from 'tsyringe';
export const wire = () => container.register('a', { useFactory: (c) => { const inner = () => c.resolve('b'); return inner(); } });
export const later = () => container.register('b', { useFactory: undefined as any }) && container.resolve('late');
