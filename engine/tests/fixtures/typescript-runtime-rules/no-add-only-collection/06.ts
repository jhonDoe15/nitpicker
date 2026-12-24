export class SessionService {
  private readonly known = new Map<new () => object, number>();

  open(key: new () => object): void {
    this.known.set(key, 1);
  }
}
