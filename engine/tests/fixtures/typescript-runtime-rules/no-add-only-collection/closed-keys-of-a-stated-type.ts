interface Limits {
  free: number;
  paid: number;
}
const LIMITS: Readonly<Limits> = { free: 1, paid: 2 };

export class PlanStore {
  readonly #known = new Map<keyof typeof LIMITS, number>();

  open(key: keyof typeof LIMITS): void {
    this.#known.set(key, 1);
  }
}
