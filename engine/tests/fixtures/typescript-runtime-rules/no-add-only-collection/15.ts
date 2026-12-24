export class SessionService {
  private readonly known = new Map<'guest' | `user-${string}`, number>();

  open(key: `user-${string}`): void {
    this.known.set(key, 1);
  }
}
