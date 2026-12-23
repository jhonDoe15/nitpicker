import type { Audit, Mailer } from "./mailer";

declare const mailer: Mailer;
declare const audit: Audit;
declare const ids: number[];
declare const lazy: { create(): Query };

interface Query {
  then(done: (value: number) => void): void;
  catch(failed: () => void): Promise<void>;
}

export function dropped(flag: boolean): void {
  mailer.send(1); // start: promise
  flag && mailer.send(2); // start: promise
  flag ? mailer.send(3) : audit.record(3); // start: promise promise
  void mailer.send(4); // start: promise
  mailer.send(5).then(() => audit.record(5)); // start: promise
  const unread = mailer.send(6); // start: promise
  fetch("/ping"); // start: promise
  lazy.create().catch(() => undefined); // start: promise
}

export async function handed(queue: Promise<void>[]): Promise<number> {
  await mailer.send(1);
  await Promise.all([mailer.send(2), audit.record(2)]);
  await Promise.all(ids.map((id) => mailer.send(id)));
  const later = mailer.send(3);
  await later;
  queue.push(mailer.send(4));
  await mailer.send(5).catch(() => undefined);
  lazy.create();
  Promise.resolve();
  return lazy.create() as unknown as number;
}

export function returned(): Promise<void> {
  return mailer.send(1);
}

export class Keeper {
  private pending?: Promise<void>;

  start(): void {
    this.pending = mailer.send(1); // start: promise kept
  }
}

export function iterated(): void {
  ids.forEach(async (id) => mailer.send(id)); // start: callback
  ids.forEach((id) => mailer.send(id)); // start: callback
  ids.forEach(mailer.send); // start: callback
  ids.filter(async (id) => id > 0); // start: callback
  ids.map(async (id) => id); // start: callback
}

export function iteratedWithoutAsync(): number[] {
  ids.forEach((id) => console.log(id));
  return ids.map((id) => id);
}

export function timed(): () => void {
  setTimeout(() => audit.record(1), 10); // start: timer
  const handle = setInterval(() => undefined, 10); // start: timer kept
  return () => clearInterval(handle);
}

export async function slept(): Promise<void> {
  await new Promise<void>((resolve) => setTimeout(resolve, 10));
  await new Promise<void>((done) => {
    setTimeout(() => done(), 10);
  });
}

declare function work(): Promise<void>;

export function returnedFromBlock(): void {
  ids.forEach((id) => { // start: callback
    return mailer.send(id);
  });
}

function relay(id: number) {
  return mailer.send(id);
}

export function byName(): void {
  ids.forEach(relay); // start: callback
}

export function typed<T extends Promise<void>>(make: () => T, both: () => Promise<void> & { id: number }): void {
  make(); // start: promise
  both(); // start: promise
}

export function indexed(jobs: Record<number, Promise<void>>): void {
  jobs[1] = work(); // start: promise kept
}

export function* produced() {
  work(); // start: promise
  yield 1;
}

export function consumesNothing(): void {
  produced();
}

export function settledByHelper(): Promise<void> {
  return new Promise<void>((resolve) => {
    const done = () => resolve();
    setTimeout(done, 1);
  });
}
