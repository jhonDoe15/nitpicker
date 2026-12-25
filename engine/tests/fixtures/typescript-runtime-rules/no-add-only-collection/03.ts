type Plan = 'daily' | 'weekly';

export class SessionService {
  private readonly known = new Map<Plan, number>();

  open(key: Plan): void {
    this.known.set(key, 1);
  }
}
