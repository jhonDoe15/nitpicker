type User = { id: string; kind: 'user' };

export class PlanStore {
  readonly #known = new Map<User['id'], number>();

  open(key: User['id']): void {
    this.#known.set(key, 1);
  }
}
