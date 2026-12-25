export class SessionService {
  private readonly known = new Map<'daily' | 'weekly', number>();

  open(key: 'daily' | 'weekly'): void {
    this.known.set(key, 1);
  }
}
