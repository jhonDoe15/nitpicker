import { typedCaseProject } from '../../../test-support/projects/typed-ts-project.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as deadlineRule } from './promise-wait-deadline.mts';
import { rule } from './require-promise-reject.mts';

const tester = typescriptRuleTester();

const waits = (body: string) =>
  `export const wait = (io) => new Promise((resolve) => { ${body} });`;
const listening = (body: string) =>
  `export const read = (peer) => new Promise((resolve, reject) => { ${body} });`;

tester.run('require-promise-reject source shapes', rule, {
  valid: [waits('io["o" + "n"]; resolve(1);'), waits('io.stream.pipe(io.target); resolve(1);')],
  invalid: [
    waits('io.on(io.event, resolve);'),
    waits('io.child.on("close", resolve); io.child.on("error", log);'),
    waits('this.image.on("load", resolve);'),
    waits('setup(wrap(resolve));'),
    waits('handlers[0 + 1](resolve);'),
    waits('makeVeryLongRunningHandlerFactory(io.configuration)()(resolve);'),
  ].map((code) => ({ code, errors: [{ messageId: 'missingReject' }] })),
});

const topLevel = (peer: string) =>
  `new Promise((resolve, reject) => { ${peer}.on("end", resolve); ${peer}.on("error", reject); });`;

tester.run('promise-wait-deadline receiver shapes', deadlineRule, {
  valid: [listening('factory().on("end", resolve); factory().on("error", reject);')],
  invalid: [topLevel('socket'), topLevel('this.socket')].map((code) => ({
    code,
    errors: [{ messageId: 'noDeadline' }],
  })),
});

const { tester: typedTester, typed } = typedCaseProject<{ messageId: string }[]>({
  prefix: 'nitpicker-executor-shapes-',
  lib: ['ES2022'],
  defaultResolution: true,
  header:
    'declare class Emitter { on(event: string, listener: (...values: unknown[]) => void): this; }\n' +
    'declare class Socket extends Emitter { id: string; }\n' +
    'declare const server: { close(callback?: (err?: Error) => void): void };\n' +
    'declare const loose: any;\n',
});

const listen = (peer: string) =>
  `export const read = () => new Promise((resolve, reject) => { ${peer}.on("end", resolve); ${peer}.on("error", reject); });`;

typedTester.run('require-promise-reject untyped callees', rule, {
  valid: [
    typed(
      'export const stop = () => new Promise<void>((resolve, reject) => { loose.run(() => undefined, resolve); reject(); });',
    ),
    typed(
      'export const stop = () => new Promise<unknown>((resolve, reject) => { server.close(reject); loose.run(resolve); });',
    ),
    typed(
      'export const stop = () => new Promise<void>((resolve, reject) => { server.close(() => reject(new Error("x"))); server.close(() => undefined); resolve(); });',
    ),
  ],
  invalid: [],
});

typedTester.run('promise-wait-deadline typed receivers', deadlineRule, {
  valid: [typed(`declare const text: string & Emitter;\n${listen('text')}`)],
  invalid: [
    typed(`declare const socket: any;\n${listen('socket')}`, [{ messageId: 'noDeadline' }]),
  ],
});
