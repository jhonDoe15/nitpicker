import { container } from 'tsyringe';
import { Mailer } from './mailer';
export const rootMailer = () => container.resolve(Mailer);
export const rootService = (token: string) => container.resolve(token);
