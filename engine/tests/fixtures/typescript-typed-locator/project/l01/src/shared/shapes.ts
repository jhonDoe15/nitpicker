import { container } from 'tsyringe';
import { Mailer } from '../mailer';
const once = <T>(fn: T) => fn;
export const lazyMailer = once((token: string) => container.resolve(token));
export const castMailer = ((token: string) => container.resolve(token)) as (t: string) => Mailer;
export const checkedMailer = ((token: string) => container.resolve<Mailer>(token)) satisfies (t: string) => Mailer;
export class Holder {
  mailer = (token: string) => container.resolve(token);
  static shared = (token: string) => container.resolve(token);
  get lazy() { return container.resolve.bind(container); }
  get fixed() { return container.resolve(Mailer); }
}
export class Built { readonly mailer = container.resolve(Mailer); }
export class Constructed { constructor(token: string) { container.resolve(token); } }
export function withDefault(token: string, m = container.resolve(token)) { return m; }
export function plain(token = Mailer) { return container.resolve(token); }
export function cradled(c: import('awilix').AwilixContainer<Record<string, Mailer>>, name: string) { return [c.cradle[name], c.cradle.fixed]; }
export interface MailSource { mailer(): Mailer }
