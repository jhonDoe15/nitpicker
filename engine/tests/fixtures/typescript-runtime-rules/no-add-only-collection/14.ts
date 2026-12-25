type SessionId = string;

export class SessionService {
  private readonly known = new Map<SessionId, number>();

  open(key: SessionId): void {
    this.known.set(key, 1);
  }
}
