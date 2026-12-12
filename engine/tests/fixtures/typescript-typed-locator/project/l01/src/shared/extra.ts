import { container } from 'tsyringe';
import { Container } from 'inversify';
import { resolveService } from './mail';
export function fixedLookup() { return container.resolve('fixed'); }
export function viaElement(token: string) { return container['resolve'](token); }
export function viaComputed(token: string) { return (container as any)[token]; }
export function viaCall(token: string) { return container.resolve.call(container, token); }
export function viaParens(token: string) { return (container.resolve)(token); }
export function viaNonNull(token: string) { return container!.resolve(token); }
export function viaPattern(token: string) { const { resolve } = container; return resolve(token); }
export function viaNested(token: string) { return () => () => container.resolve(token); }
export function viaOther(token: string) { const other = 'x'; return container.resolve(other) ?? token; }
export function viaTemplate(token: string) { return container.resolve(`${token}`); }
export function overloaded(token: string): unknown;
export function overloaded(token: number): unknown;
export function overloaded(token: unknown): unknown { return container.resolve(token); }
export const helpers = {
  find(token: string) { return container.resolve(token); },
  arrow: (token: string) => container.resolve(token),
  get lazy() { return container.resolve('lazy'); },
  nested: { deep: (token: string) => resolveService(token) },
};
export namespace Finder { export function find(token: string) { return container.resolve(token); } }
export class Wrapper {
  constructor(token: string) { this.value = container.resolve(token); }
  value: unknown;
  static of(token: string) { return new Wrapper(token); }
  method(token: string) { return Wrapper.of(token); }
}
export class Child extends Wrapper { constructor(token: string) { super(token); } }
export class FieldOnly { value = container.resolve('field'); }
export class StaticOnly { static value = container.resolve('static'); }
export class ArrowField { value = (token: string) => container.resolve(token); }
export const a1 = resolveService;
export const a2 = a1;
export const a3 = a2;
export const a4 = a3;
export const a5 = a4;
export const a6 = a5;
export const a7 = a6;
export function second(token: string) { return third(token); }
export function third(token: string) { return new Container().get(token); }
export function first(token: string) { return [second(token), direct(token)]; }
export function direct(token: string) { return container.resolveAll(token); }
export function dropsToken(token: string) { return second('fixed') ?? token; }
export function passesFunction(token: string) { return [token].map(second); }
export function bound(token: string) { return second.bind(null, token); }
export function applied(token: string) { return second.apply(null, [token]); }
export function loop(token: string): unknown { return token === '' ? loop(token) : other(token); }
export function other(token: string): unknown { return loop(token); }
export function héllo(token: string) { return container.resolve(token); }
