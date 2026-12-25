const FIRST = 'first';

export class PlanStore {
  readonly #known = new Map<typeof FIRST, number>();

  open(key: typeof FIRST): void {
    this.#known.set(key, 1);
  }
}
