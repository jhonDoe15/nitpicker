import { resolveMailer, resolveService } from './mail';
export function mailerOfTheDay() { return resolveMailer(); }
export function serviceOfTheDay(token: string) { return resolveService(token); }
export const serviceAgain = (token: string) => serviceOfTheDay(token);
export const fixedService = () => serviceOfTheDay('mailer');
