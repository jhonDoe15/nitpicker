export class Outer {
  #same = 1;
  #outer = 1;
  private byInner = 1;
  private byName = 1;
  private static byClass = 1;
  private shadowed = 1;
  build() {
    const outer = this;
    return class Inner {
      #same = 2;
      private shadowed = 2;
      private unused = 1;
      read(given: Outer) {
        return [this.#same, given.#outer, outer.byInner, given.byName, Outer.byClass, this.shadowed];
      }
    };
  }
}

export const Anonymous = class {
  private lonely = 1;
  private read = 1;
  static make() {
    return new this().read;
  }
  value() {
    return this.read;
  }
};

export class Child extends (class {
  private inHeritage = 1;
}) {
  private own = 1;
  private decorated = 1;
  private decoratedBy = 1;
  @((target: unknown, name: string) => void [target, name])
  value = this.decorated;
}

function twin(self: Twin) {
  return self.fromOutside;
}
class Twin {
  private fromOutside = 1;
  private viaCatch = 1;
  run() {
    try {
      twin(this);
    } catch (error: any) {
      error.viaCatch;
    }
    for (const self of [this]) self.viaCatch;
  }
}
export { Twin };
interface Shape {
  run(): void;
}
export class Shaped implements Shape {
  private static readonly unit = 'kg';
  private static helper(this: void): number {
    return 1;
  }
  private async *stream() {
    yield 1;
  }
  run(): void {}
}
