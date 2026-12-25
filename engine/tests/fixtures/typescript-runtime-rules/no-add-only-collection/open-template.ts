type Plan = 'free' | 'paid';

export class PlanStore {
  readonly #known = new Map<`${Plan}:${string}`, number>();

  open(key: `${Plan}:${string}`): void {
    this.#known.set(key, 1);
  }
}
