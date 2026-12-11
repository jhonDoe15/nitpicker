/** @type {Map<string, string>} */
const table = read();
table.get('a').matchAll(/a/);
/** @param {{ inner: string }} options */
function withOptions(options) {
  options.inner.replaceAll(/b/, '');
}
console.log(withOptions);
