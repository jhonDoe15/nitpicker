type Names = string[];

export class PlanStore {
  readonly #known = new Map<Names[number], number>();

  open(key: Names[number]): void {
    this.#known.set(key, 1);
  }
}
