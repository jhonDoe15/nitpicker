import type { Audit, Mailer, Notifier } from "./mailer";

declare const mailer: Mailer;
declare const notifier: Notifier;

export async function throughAwaited(): Promise<void> {
  await mailer.notify(1); // start: promise
}

export async function throughInterface(): Promise<void> {
  await notifier.notify(1); // start: promise promise
}

export interface Store {
  save(): Promise<void>;
}

export class Eager implements Store {
  async save(): Promise<void> {
    fetch("/eager"); // start: promise
  }
}

export class Plain implements Store {
  async save(): Promise<void> {
    await fetch("/plain");
  }
}

export async function implementationsDisagree(store: Store): Promise<void> {
  await store.save();
}

export function ping(depth: number): void {
  if (depth > 0) pong(depth - 1); // start: promise
}

export function pong(depth: number): void {
  ping(depth); // start: promise
  fetch("/pong"); // start: promise
}

export function declaredNotRun(audit: Audit): () => void {
  const later = () => {
    audit.record(1); // start: promise
  };
  return later;
}

export function callsDeclarer(audit: Audit): void {
  declaredNotRun(audit);
}

export async function onlyOnFailure(): Promise<void> {
  try {
    await fetch("/try");
  } catch {
    cleanup(); // start: promise
  }
}

async function cleanup(): Promise<void> {
  await fetch("/cleanup");
}

export async function callsCatcher(): Promise<void> {
  await onlyOnFailure();
}

export interface Sink {
  flush(): Promise<void>;
}

export class First implements Sink {
  async flush(): Promise<void> {
    fetch("/first"); // start: promise
  }
}

export class Second implements Sink {
  async flush(): Promise<void> {
    fetch("/second"); // start: promise
  }
}

export async function bothImplementations(sink: Sink): Promise<void> {
  await sink.flush(); // start: promise promise
}
