import debounce from 'lodash/debounce';
export function onInput(e: E) { const d = debounce(search, 200); d(e); }