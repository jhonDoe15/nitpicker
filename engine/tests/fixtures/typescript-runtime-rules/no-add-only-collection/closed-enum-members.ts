import { Level } from './plans';

export class SessionService {
  private readonly known = new Map<Level.Low | Level.High, number>();

  open(key: Level.Low | Level.High): void {
    this.known.set(key, 1);
  }
}
