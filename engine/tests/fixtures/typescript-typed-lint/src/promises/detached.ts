import type { QueryClient } from '@tanstack/query-core';
import * as jobs from './jobs';
import { runDetached, sendRaw, sendReport } from './jobs';

declare function report(id: string): Promise<void>;
declare function count(): number;

export function start(job: Promise<void> | undefined) {
  void sendReport('a');
  void jobs.sendReport('a');
  void sendRaw('a');
  void jobs.sendRaw('a');
  void runDetached(() => report('a'));
  void report('a');
  void job;
  void count();
  void (async () => {
    await report('b');
  })();
}

export function settle(client: QueryClient, local: { invalidateQueries(): Promise<void> }) {
  void report('c').catch(() => count());
  void report('d').then(() => count(), () => count());
  void report('e').then(() => count());
  void report('f').catch();
  void client.invalidateQueries({ queryKey: ['a'] });
  void client.fetchQuery({ queryKey: ['a'] });
  void local.invalidateQueries();
}
