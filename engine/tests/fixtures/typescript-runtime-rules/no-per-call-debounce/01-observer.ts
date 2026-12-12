import debounce from 'lodash/debounce';
class A { private readonly run = debounce(() => this.process(), 100); onMutation() { idle(this.run); } }