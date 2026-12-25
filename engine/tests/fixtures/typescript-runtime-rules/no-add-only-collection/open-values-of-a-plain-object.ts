const PLANS = { Free: 'free', Pro: 'pro' };

export class PlanCache {
  private readonly known = new Map<(typeof PLANS)[keyof typeof PLANS], number>();

  open(plan: (typeof PLANS)[keyof typeof PLANS], seats: number) {
    this.known.set(plan, seats);
  }
}
