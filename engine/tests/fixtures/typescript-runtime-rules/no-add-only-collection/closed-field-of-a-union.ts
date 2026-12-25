type Event = { kind: 'opened'; at: number } | Closed;
interface Closed {
  'kind': 'closed';
}

export class PlanStore {
  readonly #known = new Map<Event['kind'], number>();

  open(key: Event['kind']): void {
    this.#known.set(key, 1);
  }
}
