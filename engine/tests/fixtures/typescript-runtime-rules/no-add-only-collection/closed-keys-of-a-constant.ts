const PLANS = { daily: 1, weekly: 7 } as const;

export class SessionService {
  private readonly known = new Map<keyof typeof PLANS, number>();

  open(key: keyof typeof PLANS): void {
    this.known.set(key, 1);
  }
}
