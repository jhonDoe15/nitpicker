export class SessionService {
  private readonly known = new Map<Function | 'none', number>();

  open(key: Function | 'none'): void {
    this.known.set(key, 1);
  }
}
