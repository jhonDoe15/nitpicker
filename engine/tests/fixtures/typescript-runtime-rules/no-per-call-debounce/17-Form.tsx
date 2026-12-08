import debounce from 'lodash/debounce';
function useDebounced(fn: () => void) { return debounce(fn, 100); }