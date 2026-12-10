import { bind } from 'plain-container';
import { container } from 'tsyringe';
export const wire = () => bind('a').toDynamicValue(() => container.resolve('x'));