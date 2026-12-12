import debounce from 'lodash/debounce';
function watch() { const d = debounce(save, 100); el.on('x', () => d()); }