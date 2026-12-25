const first: string = String(Math.random());

export class PlanStore {
  readonly #known = new Map<typeof first, number>();

  open(key: typeof first): void {
    this.#known.set(key, 1);
  }
}
