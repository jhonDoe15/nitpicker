// a plain line comment
/* a block comment */
// eslint-disable-next-line no-console
/* eslint-enable */
// @ts-ignore
// @ts-expect-error reason
/* istanbul   ignore next */
// c8 ignore start
/* Stryker disable all */
// v8 IGNORE next
// prettier-ignore
// @ts-check
/// <reference types="node" />
// #region setup
// #endregion
/** @vitest-environment jsdom */
const local = 1;
/** Internal doc comment. */
function hidden(): number {
  return local;
}
/** Returns the total. */
export function total(): number {
  return hidden();
}
/** Price rounding: rounds half up to two decimals, used by invoices only. */
export const roundPrice = (value: number): number => Math.round(value * 100) / 100;
/**
 * Gets the user name.
 * @param id the user id
 */
export function getUserName(id: string): string {
  return id;
}
/**
 * Gets the user name.
 * @param id
 */
export function userName(id: string): string {
  return id;
}
/**
 * one
 * two
 * three
 * four
 * five
 * six
 */
export class Long {}
/**
 * one
 * ```ts
 * two
 * three
 * four
 * five
 * ```
 * six
 * @example
 * seven
 */
export class Fenced {}
export type Shape = {
  /** The width. */
  width: number;
  /** Height in pixels, never negative. */
  height: number;
  /** Area. */
  area(): number;
};
export interface Box {
  /** The size. */
  size: number;
}
/** Default thing {@link total}. */
export default class DefaultThing {}
/** Many. */
export const a = 1, b = 2;
/** trailing */
