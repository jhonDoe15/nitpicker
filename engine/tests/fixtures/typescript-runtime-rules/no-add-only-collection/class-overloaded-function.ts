export function build(name: string): void;
export function build(name: number): void;
export function build(name: string | number): void {
  String(name);
}

export class PlanCache {
  private readonly known = new Map<typeof build, number>();

  open(plan: typeof build, seats: number) {
    this.known.set(plan, seats);
  }
}
