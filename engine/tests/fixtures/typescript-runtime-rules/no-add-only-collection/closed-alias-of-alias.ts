type Plan = 'daily' | 'weekly';
type Period = Exclude<Plan, 'daily'> | null;

export class SessionService {
  private readonly known = new Map<Period, number>();

  open(key: Period): void {
    this.known.set(key, 1);
  }
}
