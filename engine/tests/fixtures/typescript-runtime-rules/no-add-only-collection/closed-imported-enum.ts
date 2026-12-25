import { Level } from './plans';

export class SessionService {
  private readonly known = new Map<Level, number>();

  open(key: Level): void {
    this.known.set(key, 1);
  }
}
