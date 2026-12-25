type Plan = 'free' | 'paid';
const PLANS: readonly Plan[] = ['free', 'paid'];

export class PlanStore {
  readonly #known = new Map<(typeof PLANS)[number], number>();

  open(key: (typeof PLANS)[number]): void {
    this.#known.set(key, 1);
  }
}
