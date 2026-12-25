interface Type<Made> {
  new (...values: never[]): Made;
}
interface Model extends Function {
  table: string;
}
type Constructor = { new (): object };

export class PlanStore {
  readonly #known = new Map<Type<object> | Model | Constructor, number>();

  open(key: Type<object> | Model | Constructor): void {
    this.#known.set(key, 1);
  }
}
