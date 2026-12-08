/**
 * @param {unknown} value
 * @returns {value is User}
 */
function isUser(value) { return true; }
/** @returns {asserts value} */
function check(value) {}
/** @returns {asserts value is X} */
function check2(value) {}
/** @return {string} */
function plain() {}
const parsed = JSON.parse(text);
