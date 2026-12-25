interface Plans {
  [plan: string]: number;
}

export class SessionService {
  private readonly known = new Map<keyof Plans, number>();

  open(key: keyof Plans): void {
    this.known.set(key, 1);
  }
}
