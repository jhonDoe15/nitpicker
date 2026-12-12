/** @param {number} count */
export function size(count) {
  if (count > 10) {
    return 'many';
  }
  if (count > 20) {
    return 'lots';
  }
  return 'few';
}
/** @param {string} kind */
export function label(kind) {
  if (kind === 'none') {
    return '';
  }
  return kind === 'none' ? '-' : kind;
}
