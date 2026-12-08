import debounce from 'lodash/debounce';
class A { constructor() { this.run = debounce(() => this.process(), 100); } }