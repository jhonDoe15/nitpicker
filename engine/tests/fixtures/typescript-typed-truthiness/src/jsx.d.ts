declare namespace JSX {
  interface Element {
    readonly rendered: true;
  }
  interface IntrinsicElements {
    [name: string]: { readonly [attribute: string]: unknown };
  }
}
