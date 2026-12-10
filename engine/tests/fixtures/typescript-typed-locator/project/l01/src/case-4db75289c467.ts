import { Container } from 'inversify';
function build(context: { container: Container }) { return context.container.get('b'); }
export const wire = (c: Container) => c.bind('a').toDynamicValue(build);