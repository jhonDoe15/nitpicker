import debounce from 'lodash/debounce';
class A { ngOnInit() { this.sub = fromEvent(el, 'x').subscribe(debounce(() => 1, 100)); } }