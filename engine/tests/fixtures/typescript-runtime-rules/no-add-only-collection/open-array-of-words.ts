export class SessionService {
  private readonly known: ('daily' | 'weekly')[] = [];

  open(key: 'daily' | 'weekly'): void {
    this.known.push(key);
  }
}
