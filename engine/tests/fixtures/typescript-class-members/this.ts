export class Receivers {
  private inArrow = 1;
  private inFunction = 1;
  private inExpression = 1;
  private inMethodOfObject = 1;
  private inTypedFunction = 1;
  private inOtherType = 1;
  private viaSelf = 1;
  private viaMoved = 1;
  private viaRedeclared = 1;
  private viaParameter = 1;
  private viaUntyped = 1;
  private viaCast = 1;
  private viaOptional = 1;
  private viaField = 1;
  private viaDefault = 1;
  private nested = { deep: 1 };
  private static shared = 1;
  private static sharedByThis = 1;
  private static sharedByType = 1;
  private static sharedByInstance = 1;
  private static inBlock = 1;
  private static inField = 1;
  private both = 1;
  private static both = 1;
  #hash = 1;
  static #sharedHash = 1;
  #present = 1;
  static {
    void this.inBlock;
  }
  static field = this.inField;
  static bound = function (): void {
    void Receivers.shared;
  };
  handler = (): number => this.viaField;
  constructor(other = (self: Receivers) => self.viaDefault) {
    void other;
  }
  use(thing: Receivers, type: typeof Receivers, any: any): void {
    const arrow = () => this.inArrow;
    function declared(this: unknown) {
      return (this as any).inFunction;
    }
    const expression = function (this: any) {
      return this.inExpression;
    };
    const object = {
      get(): number {
        return (this as any).inMethodOfObject;
      },
    };
    function typed(this: Receivers) {
      return this.inTypedFunction;
    }
    function other(this: Map<string, number>) {
      return (this as any).inOtherType;
    }
    const self = this;
    let moved = this;
    moved = thing as this;
    var again = this;
    var again = this;
    void [self.viaSelf, moved.viaMoved, again.viaRedeclared, thing.viaParameter, any.viaUntyped];
    void [(any as Receivers).viaCast, this?.viaOptional, this.nested.deep, type.sharedByType];
    void [this.sharedByInstance, Receivers.both, any.#hash, #present in any, type.#sharedHash];
    void [arrow, declared, expression, object, typed, other];
  }
  static make(): void {
    void this.sharedByThis;
  }
}

export class Taken {
  private plain = 1;
  private renamed = 1;
  private quoted = 1;
  private computed = 1;
  private assigned = 1;
  private byDefault = 1;
  private rested = 1;
  private inParameter = 1;
  private static onClass = 1;
  private fromSelf = 1;
  take(): void {
    const { plain, renamed: other, 'quoted': quoted, ['computed']: computed, ...rest } = this;
    let assigned;
    ({ assigned } = this);
    const [{ byDefault } = this] = [];
    const self = this;
    const { fromSelf } = self;
    void [plain, other, quoted, computed, assigned, byDefault, rest, fromSelf];
    void (({ inParameter }: Taken) => inParameter);
  }
  static read(): void {
    const { onClass } = this;
    void onClass;
  }
}
