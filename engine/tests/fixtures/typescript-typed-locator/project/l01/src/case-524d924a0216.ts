import { Container } from 'inversify';
export function build(context: { container: Container }) { return context.container.get('b'); }