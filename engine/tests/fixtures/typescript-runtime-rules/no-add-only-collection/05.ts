interface Plans {
  daily: number;
  weekly: number;
}

export class SessionService {
  private readonly known = new Map<keyof Plans, number>();

  open(key: keyof Plans): void {
    this.known.set(key, 1);
  }
}
