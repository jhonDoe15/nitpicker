/** @type {number} */
const count = 1;
/** @type {const} */ (count);
/** @type {string} */ (count);
/**
 * Describes things.
 * @param {any} first
 * @param {?string} second
 * @param {string=} third
 * @returns {Promise<*>}
 */
export function describe(first, second, third) {
  return [first, second, third];
}
/** @deprecated */
export const old = 1;
/** @param name */
export function named(name) {
  return name;
}
/** @typedef {{ a: number | null }} Shape */
/** @template T, U */
/** @import { Thing } from 'module' */
/** @import Thing from 'module' */
/** @callback Handler */
/** @overload */
/** @returns {string?} */
/** @param {{ key: 'null' }} options the options */
// a line comment
/*! legal */
