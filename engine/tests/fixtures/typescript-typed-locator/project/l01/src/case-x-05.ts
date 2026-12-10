import { container } from 'tsyringe';
export const x = [container[`resolve`]('a'), (container as any)['res' + 'olve']('a'), container?.['resolve']?.('a'), (container.resolve)('a'), container!.resolve('a'), (container as typeof container).resolveAll('a')];
