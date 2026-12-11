/** @type {string} */
let named = read();
named.matchAll(/a/);
/** @type {number} */
let count = read();
count.matchAll(/b/);
/**
 * @param {string} value
 * @param {number} [count]
 */
function withParams(value, count) {
  value.replaceAll(/c/, '');
  count.replaceAll(/d/, '');
}
/** @returns {string} */
function produce() {
  return read();
}
produce().matchAll(/e/);
/** @param {string[]} list */
function listed(list) {
  list[0].matchAll(/f/);
}
const arrow = /** @returns {String} */ () => read();
arrow().matchAll(/g/);
function untyped(value) {
  value.matchAll(/h/);
}
console.log(withParams, listed, untyped);
/**
 * ```
 * @type {number}
 * ```
 * @type {string}
 */
const fenced = read();
fenced.matchAll(/i/);
/***
 * @type {string}
 */
const starred = read();
starred.matchAll(/j/);
