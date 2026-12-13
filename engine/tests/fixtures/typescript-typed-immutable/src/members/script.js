/** @param {number[]} a @returns {number[]} */
export function js(a) { return a; }
export const value = { a: [1] };
/** @type {readonly number[]} */
export const ro = [1];
export class K { field = [1]; method(b) { return b; } }
export function plain(x, y = []) { return [x, y]; }
