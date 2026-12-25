enum Plan {
  Daily,
  Weekly,
}

export class SessionService {
  private readonly known = new Map<Plan | 'none' | undefined, number>();

  open(key: Plan | 'none' | undefined): void {
    this.known.set(key, 1);
  }
}
