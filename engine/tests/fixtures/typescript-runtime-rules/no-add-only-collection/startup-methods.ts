export class SessionService {
  private readonly known = new Map<string, number>();

  setUpSession(key: string): void {
    this.known.set(key, 1);
  }

  setupSession(key: string): void {
    this.known.set(key, 1);
  }

  configureSession(key: string): void {
    this.known.set(key, 1);
  }

  installSession(key: string): void {
    this.known.set(key, 1);
  }
}
