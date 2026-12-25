type User = { id: 'a'; [name: string]: string };

export class PlanStore {
  readonly #known = new Map<User[string], number>();

  open(key: User[string]): void {
    this.#known.set(key, 1);
  }
}
