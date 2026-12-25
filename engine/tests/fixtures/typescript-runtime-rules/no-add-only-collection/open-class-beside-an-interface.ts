export interface Plan {
  name: string;
}
export class Plan {}

export class PlanCache {
  private readonly known = new Map<Plan, number>();

  open(plan: Plan, seats: number) {
    this.known.set(plan, seats);
  }
}
