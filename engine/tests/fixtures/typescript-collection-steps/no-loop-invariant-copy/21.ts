export class A { private readonly base: Options = { a: 1 }; build(xs: Row[]) { return xs.map((x) => {
  return new Report(x, { ...this.base }); }); } }
declare class Report { constructor(x: Row, o: Options) }