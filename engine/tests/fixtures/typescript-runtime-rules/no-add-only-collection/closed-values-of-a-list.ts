const PLANS = ['daily', 'weekly'] as const;

export class SessionService {
  private readonly known = new Map<(typeof PLANS)[number], number>();

  open(key: (typeof PLANS)[number]): void {
    this.known.set(key, 1);
  }
}
