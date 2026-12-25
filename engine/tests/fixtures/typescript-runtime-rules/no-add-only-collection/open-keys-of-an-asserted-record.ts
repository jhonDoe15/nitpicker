const LIMITS = { free: 1 } as Record<string, number>;

export class PlanStore {
  readonly #known = new Map<keyof typeof LIMITS, number>();

  open(key: keyof typeof LIMITS): void {
    this.#known.set(key, 1);
  }
}
