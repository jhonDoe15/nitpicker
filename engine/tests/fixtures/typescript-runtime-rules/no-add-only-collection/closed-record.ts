export class SessionService {
  private readonly known: Record<'daily' | 'weekly', number[]> = [];

  open(key: 'daily' | 'weekly'): void {
    this.known[key] = [];
  }
}
