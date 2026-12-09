import { later, libraryCheck, libraryThunk, store } from './library';
import { supportBus, supportCheck, supportThunk } from './test-support/checks';

type Context = { sessions: number };
type Unsubscribe = () => void;
type Handler = () => void;
declare function hasSessions(count: number): (context: Context) => void;
declare function load(): number;
declare function run(check: (context: Context) => void): void;
declare function runVoid(task: () => void): void;
declare function runAny(task: () => object): void;
declare function schedule(task: () => () => void): () => void;
declare function subscribe(listener: () => void): () => void;
declare function onReady(): () => void;
declare function watchAll(): () => void;
declare function track(atom: string, listener: () => void): () => void;
declare function makeStub(): (() => void) & { calls: number };
declare function makeObject(): { (): void; extra: number };
declare function makeCallable(): { (): void };
declare function makeHandler(): Handler;
declare function overloaded(value: string): () => void;
declare function overloaded(value: number): number;
declare function identity<T>(value: T): T;
declare const stop: () => Unsubscribe;
declare const either: (() => () => void) | (() => () => number);
declare const maybe: { make(): () => void } | undefined;
declare const callback: () => void;

hasSessions(1)({ sessions: 1 });
run(hasSessions(1));
load();
subscribe(() => {});
track('a', () => {});
schedule(() => () => {});
stop();
store.track('a', () => {});
later.stop();
store.watchers(1);
libraryCheck(1);
libraryThunk();
onReady();
watchAll();
makeStub();
makeObject();
overloaded(1);
supportBus.on(() => {});

hasSessions(1);
hasSessions(2)!;
(hasSessions(3));
(hasSessions(4) as () => void);
makeCallable();
makeHandler();
overloaded('a');
identity(callback);
either();
maybe?.make();
supportCheck(1);
supportThunk();
supportBus.fire();
run((context) => hasSessions(1));
run((context) => { hasSessions(1); });
runVoid(() => hasSessions(1));
runVoid(() => libraryCheck(1));
runVoid(() => supportCheck(1));
runVoid(() => hasSessions(1)!);
runAny(() => hasSessions(1));
const lazy: () => () => void = () => hasSessions(1);
const quiet: () => void = () => hasSessions(1);

function check() {
  hasSessions(1);
  hasSessions(2);
}

export { check, lazy, quiet };
