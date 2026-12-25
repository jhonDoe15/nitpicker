export class SessionService {
  private readonly known = new Set<'daily' | 'weekly'>();

  open(key: 'daily' | 'weekly'): void {
    this.known.add(key);
  }
}
