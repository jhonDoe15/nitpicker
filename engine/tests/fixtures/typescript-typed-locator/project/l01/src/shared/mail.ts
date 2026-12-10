import { container } from 'tsyringe';
import { Mailer } from '../mailer';
export const resolveMailer = (): Mailer => container.resolve(Mailer);
export const resolveService = <T>(token: unknown): T => container.resolve<T>(token);
export function noLookup(): number { return 1; }
