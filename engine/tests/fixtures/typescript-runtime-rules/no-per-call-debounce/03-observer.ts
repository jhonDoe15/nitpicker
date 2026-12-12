import debounce from 'lodash/debounce';
class A { init() { el.addEventListener('x', debounce(() => this.process(), 100)); } }