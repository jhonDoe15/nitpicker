import { LIMITS } from 'some-library';

export class PlanStore {
  readonly #known = new Map<keyof typeof LIMITS, number>();

  open(key: keyof typeof LIMITS): void {
    this.#known.set(key, 1);
  }
}
