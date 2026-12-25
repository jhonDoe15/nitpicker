export class SessionService {
  constructor() {
    this.known = new Map<'daily' | 'weekly', number>();
  }

  open(key: 'daily' | 'weekly'): void {
    this.known.set(key, 1);
  }
}
