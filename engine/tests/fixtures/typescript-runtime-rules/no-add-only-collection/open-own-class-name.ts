interface Class {
  id: string;
  pupils: string[];
}

export class PlanStore {
  readonly #known = new Map<Class, number>();

  open(key: Class): void {
    this.#known.set(key, 1);
  }
}
