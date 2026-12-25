type Plan = 'free' | 'paid';
const PLANS = ['free', 'paid'] as const satisfies readonly Plan[];
const PAID = ['paid'] satisfies Array<Plan>;

export class PlanStore {
  readonly #known = new Map<(typeof PLANS)[number] | (typeof PAID)[number], number>();

  open(key: (typeof PLANS)[number] | (typeof PAID)[number]): void {
    this.#known.set(key, 1);
  }
}
