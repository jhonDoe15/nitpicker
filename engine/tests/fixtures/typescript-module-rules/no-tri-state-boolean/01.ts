export function toggle(on?: boolean, off: boolean | undefined = undefined, ...rest: (true | false | null)[]): boolean | undefined {
  return on;
}
export const arrow = async (value: (boolean | null)): Promise<boolean | undefined> => value ?? undefined;
export function promised(): Promise<(undefined | boolean)> {
  return Promise.resolve(undefined);
}
export function literal(flag: true | false | undefined, other: (true) | false | null, three: true | undefined): void {}
export class Box {
  enabled?: boolean;
  #hidden: boolean | null = null;
  'quoted'?: boolean;
  [computed]?: boolean;
  constructor(private readonly visible?: boolean, public shown: boolean | undefined = undefined) {}
  set(value?: boolean): void {}
  declare(value: boolean | undefined): void;
  declare(value: unknown): void {}
}
export class Child extends Box {
  override set(value?: boolean): void {}
  override enabled?: boolean;
}
export abstract class Shape {
  abstract draw(fill?: boolean): void;
}
export interface ButtonProps {
  disabled?: boolean;
  pressed: boolean | undefined;
  nested: { inner?: boolean };
}
export type CardProps = { open?: boolean; inner: { deep?: boolean } };
export interface Settings {
  verbose?: boolean;
  check(flag?: boolean): boolean | null;
  call: (flag?: boolean) => Promise<boolean | undefined>;
  new (flag?: boolean): Settings;
  (flag?: boolean): void;
}
export type Fn = (a?: boolean, b?: boolean | undefined) => void;
export type Ctor = new (a?: boolean) => void;
export declare function declared(a?: boolean): boolean | undefined;
const { a = 1 } = {} as { a?: number };
function destructured({ on }: { on?: boolean }, [x]: [boolean?]): void {}
/** @param {boolean} [flag] */
function documented(flag) {}
/**
 * @returns {Promise<boolean|undefined>}
 */
function returning() {}
/** @type {?boolean} */
let typed;
/** @param {boolean=} flag
 * @param {boolean} other */
function both(flag, other) {}
/** @typedef {undefined | boolean} Maybe */
/** @prop {boolean | null} p */
/** @param {string} [name] */
/* @param {boolean} [flag] */
export class Decorated {
  m(@dec a?: boolean, @first() @second.x() b?: boolean | null) {}
  constructor(@inject() c?: boolean) {}
}
