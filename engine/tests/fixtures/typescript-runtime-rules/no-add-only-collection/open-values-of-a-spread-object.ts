import { more } from './more';

const PLANS = { Free: 'free', ...more } as const;

export class PlanCache {
  private readonly known = new Map<(typeof PLANS)[keyof typeof PLANS], number>();

  open(plan: (typeof PLANS)[keyof typeof PLANS], seats: number) {
    this.known.set(plan, seats);
  }
}
