import { type AnyPlan, Plan } from './plan-values';

export class PlanCache {
  private readonly known = new Map<AnyPlan | Plan, number>();

  open(plan: AnyPlan | Plan, seats: number) {
    this.known.set(plan, seats);
  }
}
