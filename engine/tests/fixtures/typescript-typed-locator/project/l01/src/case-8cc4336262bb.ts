import { container } from 'tsyringe';
import { resolveMailer } from './shared/mail';
export const wire = () => container.register('a', { useFactory: () => resolveMailer() });