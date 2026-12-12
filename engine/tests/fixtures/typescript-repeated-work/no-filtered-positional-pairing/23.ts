export class Box { a: number[] = []; b: number[] = []; run() { for (let i = 0; i < this.a.length; i++) {
  use(this.a[i], this.b[i]); } } }
declare function use(...xs: unknown[]): void;