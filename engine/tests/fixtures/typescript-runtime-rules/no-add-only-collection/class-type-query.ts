class Entity {}

export class SessionService {
  private readonly known = new Map<typeof Entity, number>();

  open(key: typeof Entity): void {
    this.known.set(key, 1);
  }
}
