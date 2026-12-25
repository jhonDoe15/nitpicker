export class SessionService {
  private readonly known = new Map<Function | string, number>();

  open(key: Function | string): void {
    this.known.set(key, 1);
  }
}
