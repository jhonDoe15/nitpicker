export class SessionService {
  private readonly known = new Map<string, number>();

  defineSession(key: string): void {
    this.known.set(key, 1);
  }
}
