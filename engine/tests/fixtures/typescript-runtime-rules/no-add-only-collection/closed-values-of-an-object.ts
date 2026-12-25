export const Plan = { Free: 'free', Pro: 'pro' } as const;
export type Plan = (typeof Plan)[keyof typeof Plan];

export class PlanCache {
  private readonly known = new Map<Plan, number>();

  open(plan: Plan, seats: number) {
    this.known.set(plan, seats);
  }
}
