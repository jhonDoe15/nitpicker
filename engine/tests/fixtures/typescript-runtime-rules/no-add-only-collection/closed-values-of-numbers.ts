const LEVELS = { Low: -1, High: 1 } as const;

export class PlanCache {
  private readonly known = new Map<(typeof LEVELS)[keyof typeof LEVELS], number>();

  open(plan: (typeof LEVELS)[keyof typeof LEVELS], seats: number) {
    this.known.set(plan, seats);
  }
}
