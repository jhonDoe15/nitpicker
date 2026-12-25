type Type = string;

export class PlanStore {
  readonly #known = new Map<Type, number>();

  open(key: Type): void {
    this.#known.set(key, 1);
  }
}
