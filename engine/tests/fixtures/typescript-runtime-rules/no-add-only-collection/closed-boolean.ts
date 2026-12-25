export class SessionService {
  private readonly known = new Map<boolean, number>();

  open(key: boolean): void {
    this.known.set(key, 1);
  }
}
