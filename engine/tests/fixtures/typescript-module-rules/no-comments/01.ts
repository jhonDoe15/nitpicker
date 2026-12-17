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
/**
 * Point 1.
 * Point 2.
 * Point 3.
 * Point 4.
 * Point 5.
 * Point 6.
 * Point 7.
 * Point 8.
 * Point 9.
 * Point 10.
 * Point 11.
 */
export function longMember(): void {}
/**
 * Intro.
 * - Item 1.
 * - Item 2.
 * - Item 3.
 * - Item 4.
 * - Item 5.
 * - Item 6.
 * - Item 7.
 * - Item 8.
 * - Item 9.
 * - Item 10.
 * - Item 11.
 * - Item 12.
 * @param id the id
 * @returns the thing
 */
export function listed(id: string): string {
  return id;
}
/**
 * Detail 1.
 * Detail 2.
 * Detail 3.
 * Detail 4.
 * Detail 5.
 * Detail 6.
 * Detail 7.
 * Detail 8.
 * Detail 9.
 * Detail 10.
 * Detail 11.
 * Detail 12.
 * Detail 13.
 * Detail 14.
 * Detail 15.
 * Detail 16.
 * Detail 17.
 * Detail 18.
 * Detail 19.
 * Detail 20.
 * Detail 21.
 */
export interface HugeType {}
/** trailing */
