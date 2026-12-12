import { Container } from 'inversify';
export const wire = (c: Container) => c.bind('a').toDynamicValue((context) => context.container.get('b'));