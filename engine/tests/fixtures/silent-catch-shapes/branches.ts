import makeDebug from 'debug';

declare const logger: { warn(...parts: unknown[]): void; error(...parts: unknown[]): void };
declare const handlers: Record<string, (value: unknown) => unknown>;
declare const list: (() => unknown)[];
declare const groups: unknown[][];
declare const Wrapper: new (value: unknown) => unknown;
declare const results: { push(value: unknown): void };
declare const last: { id: string };
declare function run(): unknown;
declare function make(value: unknown): string;
declare function load(): unknown;

const debug = makeDebug('app');
const required = require('debug')('app');
let unset: (value: unknown) => void;

export function callsTheCaughtValue(): void {
  try {
    run();
  } catch (error: any) {
    error();
  }
}

export function asksTheCaughtValue(): void {
  try {
    run();
  } catch (error: any) {
    error.report();
  }
}

export function marksTheCaughtValue(): void {
  try {
    run();
  } catch (error: any) { // swallowed
    error.handled = true;
    logger.warn(error);
  }
}

export function keepsTheMessageFirst(): void {
  try {
    run();
  } catch (error: any) { // swallowed
    let message = '';
    message = error.message;
    logger.warn(message);
  }
}

export function testsAMemberOfAnEntry(): void {
  try {
    run();
  } catch (error: any) { // swallowed
    if (groups[0]!.length > 0 && error) {
      logger.warn(error);
    }
  }
}

export function negatesTheValue(): void {
  try {
    run();
  } catch (error: any) {
    !error;
  }
}

export function wrapsAndDrops(): void {
  try {
    run();
  } catch (error) {
    new Wrapper(error);
  }
}

export function callsAComputedEntry(): void {
  try {
    run();
  } catch (error) { // swallowed
    list[0]!();
    logger.warn(error);
  }
}

export function passesToAComputedEntry(): void {
  try {
    run();
  } catch (error) {
    handlers['failure']!(error);
  }
}

export function returnsAPromisedLoad(): unknown {
  try {
    return run();
  } catch {
    return Promise.resolve(load());
  }
}

export function keepsASpreadEntry(): void {
  try {
    run();
  } catch { // swallowed
    results.push({ ...last });
  }
}

export function keepsAQuotedKey(): void {
  try {
    run();
  } catch { // swallowed
    results.push({ 'id': last.id });
  }
}

export function keepsInAnEntry(): void {
  try {
    run();
  } catch { // swallowed
    groups[0]!.push(last.id);
  }
}

export function answersWithEmptyParts(): unknown {
  try {
    return run();
  } catch { // swallowed
    return { items: [], seen: {}, byId: new Map(), more: undefined };
  }
}

export function makesAnUnnamedKind(): unknown {
  try {
    return run();
  } catch {
    return new (list[0] as any)();
  }
}

export function logsThroughADebugger(): void {
  try {
    run();
  } catch (error) { // swallowed
    debug(error);
  }
}

export function logsThroughARequiredDebugger(): void {
  try {
    run();
  } catch (error) { // swallowed
    required(error);
  }
}

export function callsAnUnsetFunction(): void {
  try {
    run();
  } catch (error) {
    unset(error);
  }
}

export function collectsIntoALateList(): void {
  try {
    run();
  } catch (error) {
    let parts: unknown[];
    parts!.push(error);
  }
}

export function collectsIntoACopy(): void {
  try {
    run();
  } catch (error) { // swallowed
    const seen = new Map();
    const parts = new Set(seen);
    parts.add(error);
    logger.warn(parts);
  }
}

export function collectsIntoAFreshArray(): void {
  try {
    run();
  } catch (error) { // swallowed
    const parts = Array.from([]) as unknown[];
    parts.push(error);
    logger.warn(parts);
  }
}

export function collectsIntoAMadeList(): void {
  try {
    run();
  } catch (error) {
    const parts = makeList();
    parts.push(error);
  }
}

export function reportsThroughARecursiveHelper(): void {
  try {
    run();
  } catch (error) { // swallowed
    again(error);
  }
}

export function reportsThroughACollectingHelper(): void {
  try {
    run();
  } catch (error) { // swallowed
    collect(error);
  }
}

export function reportsThroughAStoringHelper(): void {
  try {
    run();
  } catch (error) { // swallowed
    store(error);
  }
}

export function reportsThroughACountingHelper(): void {
  try {
    run();
  } catch (error) { // swallowed
    count(error);
  }
}

export function reportsThroughAComputingHelper(): void {
  try {
    run();
  } catch (error) {
    compute(error);
  }
}

export function reportsThroughAShapeHelper(): void {
  try {
    run();
  } catch (error) {
    shape(error);
  }
}

export function reportsThroughAMatchingHelper(): void {
  try {
    run();
  } catch (error) {
    match(error);
  }
}

export function reportsThroughAKindHelper(): void {
  try {
    run();
  } catch (error) {
    kind(error);
  }
}

export function reportsThroughARemembering(): void {
  try {
    run();
  } catch (error) {
    remember(error);
  }
}

export function reportsThroughAnIdleHelper(): void {
  try {
    run();
  } catch (error) { // swallowed
    idle(error);
  }
}

export function logsThroughAnUndeclaredMaker(): void {
  try {
    run();
  } catch (error) {
    const note = createNote('app');
    note(error);
  }
}

export function warnsOnADollar(): void {
  try {
    run();
  } catch (error) {
    $.warn(error);
  }
}

export function parsesAComputedText(): unknown {
  try {
    return JSON.parse(list[0]!() as string);
  } catch {
    return null;
  }
}

export function emptyTry(): void {
  try {
  } catch { // swallowed
    logger.warn('nothing ran');
  }
}

export function parsesMadeText(text: unknown): unknown {
  try {
    return JSON.parse(make(text));
  } catch {
    return null;
  }
}

export function parsesAfterAComputedCall(text: string): unknown {
  try {
    list[0]!();
    return JSON.parse(text);
  } catch { // swallowed
    return null;
  }
}

export class Client {
  static {
    run();
  }

  handler;
  #quiet = () => {};
  private report = (error: unknown) => logger.warn(error);
  private last: unknown;

  viaAProperty(): void {
    try {
      run();
    } catch (error) { // swallowed
      this.report(error);
    }
  }

  viaAFieldWithoutAValue(): void {
    try {
      run();
    } catch (error) {
      this.handler(error);
    }
  }

  viaAPrivateField(): void {
    try {
      run();
    } catch { // swallowed
      this.#quiet();
    }
  }

  viaAMissingMember(): void {
    try {
      run();
    } catch (error) {
      this.missing(error);
    }
  }
}

function remember(error: unknown): void {
  last.id = String(error);
}

function idle(error: unknown): void {
  logger.warn(error);
  ;
}

function makeList(): unknown[] {
  return [];
}

function again(error: unknown): void {
  logger.warn(error);
  again(error);
}

function collect(error: unknown): void {
  const parts: unknown[] = [];
  parts.push(error);
  logger.warn(parts);
}

function store(error: unknown): void {
  let seen: unknown;
  seen = error;
  logger.warn(seen);
}

function count(error: unknown): void {
  let tries = 0;
  tries++;
  logger.warn(error, tries);
}

function compute(error: unknown): void {
  const text = logShape(handlers['text']!(error));
  logger.warn(text);
  return;
}

function shape(error: any): void {
  const label = 'failure';
  if (error) {
    logger.warn(label);
  }
  if (typeof error) {
    logger.warn(label);
  }
  if ('message' in error) {
    logger.warn(label);
  }
  if (!error || error['code']) {
    logger.warn(label);
  }
}

function match(error: unknown): void {
  if (error === last.id) {
    logger.warn('matched');
  }
}

function kind(error: unknown): void {
  if (error instanceof RangeError) {
    logger.error(error);
  }
}

function logShape(value: unknown): unknown {
  logger.warn(value);
  return value;
}
