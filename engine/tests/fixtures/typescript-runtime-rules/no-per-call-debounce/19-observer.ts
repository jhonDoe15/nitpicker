import debounce from 'lodash/debounce';
function init() { const d = debounce(save, 100); d(); }