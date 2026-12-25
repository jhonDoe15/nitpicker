export class SessionService {
  private readonly known: Map<1 | 2, number> = new Map();

  open(key: 1 | 2): void {
    this.known.set(key, 1);
  }
}
