export class SessionService {
  private readonly known = new Set<() => void>();

  open(key: () => void): void {
    this.known.add(key);
  }
}
