const NAMES = ['free', 'paid'] satisfies string[];

export class PlanStore {
  readonly #known = new Map<(typeof NAMES)[number], number>();

  open(key: (typeof NAMES)[number]): void {
    this.#known.set(key, 1);
  }
}
