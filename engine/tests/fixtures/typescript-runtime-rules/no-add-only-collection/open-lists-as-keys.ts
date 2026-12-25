export class SessionService {
  private readonly known = new Map<readonly string[], number>();

  open(key: readonly string[]): void {
    this.known.set(key, 1);
  }
}
