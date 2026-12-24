declare function report(id: string): Promise<void>;
declare const logger: { error(value: Error): void };

class Reports {
  async send(id: string): Promise<void> {
    try {
      await report(id);
    } catch (error) {
      logger.error(error as Error);
    }
  }
}

class Relay {
  async send(id: string): Promise<void> {
    await report(id);
  }
}

export function start(reports: Reports | undefined, relay: Relay | undefined) {
  void reports?.send('a');
  void reports?.['send']('a');
  void reports?.['send' as const]('a');
  void relay?.['send']('a');
}
