export class SessionService {
  private readonly known = new Map<Function, number>();

  open(key: Function): void {
    this.known.set(key, 1);
  }
}
