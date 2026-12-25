declare function close(): Promise<void>;

export class Shutdown {
  private closing?: Promise<void>;
  private started = false;
  private opened: Promise<void> | undefined;
  private fallback: number | undefined;
  private later: (() => void) | undefined;
  private total = 0;
  private static readonly limit = 20;
  private static readonly idle = 20;

  stop(): void {
    this.closing ??= close().then(() => undefined);
    this.started &&= Boolean(close());
    this.opened ||= new Promise(() => undefined);
    this.fallback ??= 1;
    this.later ??= () => void close();
    this.total += Number(close());
  }

  cap(): number {
    const { limit: most } = Shutdown;
    return most;
  }
}
