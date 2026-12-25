type Model = abstract new (...values: never[]) => object;

export class SessionService {
  private readonly known = new Map<Model, number>();

  open(key: Model): void {
    this.known.set(key, 1);
  }
}
