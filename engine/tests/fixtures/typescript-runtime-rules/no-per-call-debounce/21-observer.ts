import debounce from 'lodash/debounce';
class A { onMutation() { requestIdleCallback(debounce(this.processMutations, 100)); } }