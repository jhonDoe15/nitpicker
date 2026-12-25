type User = { id: 'a'; [name: string]: string };

export class PlanStore {
  readonly #known = new Map<User['name'], number>();

  open(key: User['name']): void {
    this.#known.set(key, 1);
  }
}
