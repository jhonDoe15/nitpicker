import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './timeout-abandons-operation.mts';

const tester = typescriptRuleTester();
const abandoned = (timeout: string, operation: string) => [
  { messageId: 'noSignal', data: { timeout, operation, parameter: '' } },
];
const ignored = (timeout: string, operation: string, parameter: string) => [
  { messageId: 'ignoredSignal', data: { timeout, operation, parameter } },
];

const REJECT_AFTER =
  'const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));\n';
const PROMISE = 'a `new Promise` around `setTimeout`';
const REJECT_AFTER_CALL = '`rejectAfter(...)`';

tester.run('timeout-abandons-operation', rule, {
  valid: [
    `${REJECT_AFTER}export const run = (tasks) => Promise.race([Promise.all(tasks), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (executor) => Promise.race([new Promise(executor), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (handler) => Promise.race([Promise.resolve(1).then(handler), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = () => Promise.race([Promise.resolve(1).then(() => { return; }), rejectAfter(10)]);`,
    'const pause = (emitter, name) => new Promise((resolve) => { emitter[name](); setTimeout(resolve, 5); }); export const run = () => Promise.race([sendPayment(), pause(bus, "x")]);',
    'export const run = (ms, signal) => Promise.race([sendPayment({ signal }), new Promise((_, reject) => setTimeout(reject, ms))]);',
    `${REJECT_AFTER}export const run = (controller) => Promise.race([sendPayment({ signal: controller.signal }), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (ms) => Promise.race([sendPayment({ signal: AbortSignal.timeout(ms) }), rejectAfter(ms)]);`,
    `${REJECT_AFTER}export const run = (ms) => Promise.race([sendPayment(AbortSignal.timeout(ms)), rejectAfter(ms)]);`,
    `${REJECT_AFTER}export const run = (signal) => Promise.race([sendPayment(1, signal), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (abortSignal) => Promise.race([readFile("a", { abortSignal }), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (options) => Promise.race([sendPayment(options), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (extra) => Promise.race([sendPayment({ ...extra }), rejectAfter(10)]);`,
    `${REJECT_AFTER}const OPTIONS = { signal: AbortSignal.timeout(5) }; export const run = () => Promise.race([sendPayment(OPTIONS), rejectAfter(10)]);`,
    `${REJECT_AFTER}export async function run() { const controller = new AbortController(); try { return await Promise.race([sendPayment(), rejectAfter(10)]); } finally { controller.abort(); } }`,
    `${REJECT_AFTER}export const run = (controller) => Promise.race([sendPayment(), rejectAfter(10)]).catch((error) => { controller.abort(); throw error; });`,
    'export const run = (controller, ms) => Promise.race([sendPayment(), new Promise((_, reject) => setTimeout(() => { controller.abort(); reject(new Error("t")); }, ms))]);',
    `${REJECT_AFTER}export async function run(conn) { const result = await Promise.race([query(conn), rejectAfter(10)]); conn.destroy(); return result; }`,
    'export const run = () => Promise.race([nextEvent(), new Promise((resolve) => setTimeout(resolve, 50))]);',
    'export const run = () => Promise.race([nextEvent(), new Promise((resolve, reject) => setTimeout(resolve, 50))]);',
    'import { setTimeout as delay } from "node:timers/promises"; export const run = () => Promise.race([sendPayment(), delay(10)]);',
    'import { once } from "node:events"; export const run = (ms) => Promise.race([sendPayment(), once(AbortSignal.timeout(ms), "abort")]);',
    `${REJECT_AFTER}export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)); export const run = () => Promise.race([sleep(5), rejectAfter(10)]);`,
    `${REJECT_AFTER}const { race } = Promise; export const run = () => race([sendPayment(), rejectAfter(10)]);`,
    `${REJECT_AFTER}export async function run() { const controller = new AbortController(); try { return await Promise.race([sendPayment(), rejectAfter(10)]); } catch (error) { controller.abort(); throw error; } }`,
    `${REJECT_AFTER}export async function run(client) { try { return await Promise.race([client.send(), rejectAfter(10)]); } catch (error) { client.destroy(); throw error; } }`,
    `${REJECT_AFTER}export const run = (signal) => { const send = () => fetchPayment({ signal }); return Promise.race([send(), rejectAfter(10)]); };`,
    `${REJECT_AFTER}export const run = (fn) => Promise.race([Promise.resolve(1), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (items) => Promise.race([...items, rejectAfter(10)]);`,
    'export const run = (a, b) => Promise.race([a(), b()]);',
    'export const run = (a, b) => Promise.all([sendPayment(), sleep(b)]);',
    'export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms)); export const run = () => Promise.race([sleep(1), sleep(2)]);',
    'export const run = () => Promise.race([sendPayment(), pause(10)]);',
    'import { rejectAfter } from "./timers.js"; export const run = (signal) => Promise.race([sendPayment(signal), rejectAfter(10)]);',
    'const Promise = { race: () => 1 }; export const run = () => Promise.race([sendPayment(), setTimeout(() => 1, 10)]);',
    'export const get = (url) => Promise.race([fetch(url, { signal: AbortSignal.timeout(10) }), new Promise((_, reject) => setTimeout(reject, 10))]);',
    'import { setTimeout as delay } from "node:timers/promises"; export const run = (signal) => Promise.race([sendPayment({ signal }), delay(10)]);',
    'export const run = (pending) => Promise.race([pending, new Promise((_, reject) => setTimeout(reject, 10))]);',
    'export const run = () => Promise.race([(async () => 1)(), new Promise((_, reject) => setTimeout(reject, 10))]);',
    `${REJECT_AFTER}export const run = (a, b) => Promise.race([a ? a ? a ? a ? a ? a ? sendPayment() : b : b : b : b : b : b, rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (controller) => Promise.race([sendPayment(controller.signal), rejectAfter(10)]);`,
    `${REJECT_AFTER}export const run = (...args) => Promise.race([sendPayment(...args), rejectAfter(10)]);`,
  ],
  invalid: [
    ...[
      'export const send = ({ url, ...rest }, retries = 1) => post(url); export const run = () => Promise.race([send({}), rejectAfter(10)]);',
      'export async function run() { try { await Promise.race([sendPayment(), rejectAfter(10)]); } catch (error) { log(error); } other.abort(); }',
      'export async function run(handle, name) { handle[name](); return Promise.race([sendPayment(), rejectAfter(10)]); }',
      'await Promise.race([sendPayment(), rejectAfter(10)]);',
      'export const run = () => Promise.race([Promise.resolve().then(() => { return sendPayment(); }), rejectAfter(10)]);',
      'export const run = (step, other) => { Promise.race([sendPayment(), rejectAfter(10)])[step](done); other.abort(); };',
      'export const run = () => Promise.race([new Promise((resolve) => { const id = 1; sendPayment(resolve, id); }), rejectAfter(10)]);',
    ].map((body) => ({
      code: `${REJECT_AFTER}${body}`,
      errors: abandoned(
        REJECT_AFTER_CALL,
        body.startsWith('export const send') ? 'send' : 'sendPayment',
      ),
    })),
    {
      code: `${REJECT_AFTER}export const send = ({ signal }) => post(); export const run = () => Promise.race([send({}), rejectAfter(10)]);`,
      errors: ignored(REJECT_AFTER_CALL, 'send', 'signal'),
    },
    {
      code: `${REJECT_AFTER}export const run = (step) => Promise.race([sendPayment()[step](), rejectAfter(10)])[step](done);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment()[step]'),
    },
    {
      code: 'const pause = ({ ms }) => new Promise((_, reject) => setTimeout(reject, ms)); export const run = () => Promise.race([sendPayment(), pause({ ms: 1 })]);',
      errors: abandoned('`pause(...)`', 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = (args) => Promise.race([sendPayment(args[0]), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment(), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: 'export const run = (ms) => Promise.race([sendPayment(), new Promise((_, reject) => setTimeout(reject, ms))]);',
      errors: abandoned(PROMISE, 'sendPayment'),
    },
    {
      code: 'export const run = (order) => Promise.race([paymentGateway.charge(order), new Promise((_, reject) => setTimeout(() => reject(new Error("t")), 5))]);',
      errors: abandoned(PROMISE, 'paymentGateway.charge'),
    },
    {
      code: `${REJECT_AFTER}export const run = async () => { const result = await Promise.race([rejectAfter(10), sendPayment()]); return result; };`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => { const pending = sendPayment(); return Promise.race([pending, rejectAfter(10)]); };`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment().then((r) => r.id), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([Promise.all([charge(), notify()]), rejectAfter(10)]);`,
      errors: [
        ...abandoned(REJECT_AFTER_CALL, 'charge'),
        ...abandoned(REJECT_AFTER_CALL, 'notify'),
      ],
    },
    {
      code: `${REJECT_AFTER}export const run = (a, b) => Promise.race([charge(a), charge(b), rejectAfter(10)]);`,
      errors: [
        ...abandoned(REJECT_AFTER_CALL, 'charge'),
        ...abandoned(REJECT_AFTER_CALL, 'charge'),
      ],
    },
    {
      code: `${REJECT_AFTER}const timeout = rejectAfter(10); export const run = () => Promise.race([sendPayment(), timeout]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment(), rejectAfter(10).catch(() => undefined)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: 'import * as timers from "timers/promises"; export const run = () => Promise.race([sendPayment(), timers.setTimeout(10).then(() => Promise.reject(new Error("t")))]);',
      errors: abandoned('`setTimeout` from `node:timers/promises`', 'sendPayment'),
    },
    {
      code: 'import { once } from "node:events"; export const run = (ms) => Promise.race([sendPayment(), once(AbortSignal.timeout(ms), "abort").then(() => { throw new Error("t"); })]);',
      errors: abandoned('`once(AbortSignal.timeout(...), "abort")`', 'sendPayment'),
    },
    {
      code: 'import { rejectAfter } from "./timers.js"; export const run = () => Promise.race([sendPayment(), rejectAfter(10)]);',
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}async function charge(order, signal) { return order; }\nexport const run = (order) => Promise.race([charge(order), rejectAfter(10)]);`,
      errors: ignored(REJECT_AFTER_CALL, 'charge', 'signal'),
    },
    {
      code: `${REJECT_AFTER}async function charge(order, abort?: AbortSignal) { return order; }\nexport const run = (order) => Promise.race([charge(order), rejectAfter(10)]);`,
      errors: ignored(REJECT_AFTER_CALL, 'charge', 'abort'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment({ signal: undefined }), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment("order"), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([sendPayment({ timeout: 5 }), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    ...['cancelReason', 'abortedCount', 'req', 'request', 'ctx', 'context', 'params', 'config'].map(
      (name) => ({
        code: `${REJECT_AFTER}export const run = (${name}) => Promise.race([charge(${name}), rejectAfter(10)]);`,
        errors: abandoned(REJECT_AFTER_CALL, 'charge'),
      }),
    ),
    {
      code: `${REJECT_AFTER}export async function run(db) { const result = await Promise.race([sendPayment(), rejectAfter(10)]); db.destroy(); return result; }`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}const P = Promise; export const run = () => P.race([sendPayment(), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: 'export const run = (ms) => globalThis.Promise.race([sendPayment(), new globalThis.Promise((_, reject) => window.setTimeout(reject, ms))]);',
      errors: abandoned(PROMISE, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([new Promise((resolve) => sendPayment(resolve)), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = () => Promise.race([Promise.resolve().then(() => sendPayment()), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
    {
      code: `${REJECT_AFTER}export const run = (card) => Promise.race([card ? charge() : invoice(), rejectAfter(10)]);`,
      errors: [
        ...abandoned(REJECT_AFTER_CALL, 'charge'),
        ...abandoned(REJECT_AFTER_CALL, 'invoice'),
      ],
    },
    {
      code: 'import { setTimeout as delay } from "node:timers/promises"; export const run = () => Promise.race([sendPayment(), delay(10).then(() => { throw new Error("timeout"); })]);',
      errors: abandoned('`setTimeout` from `node:timers/promises`', 'sendPayment'),
    },
    {
      code: 'import { setTimeout as delay } from "node:timers/promises"; async function timeoutAfter(ms) { await delay(ms); throw new Error("timeout"); }\nexport const run = () => Promise.race([sendPayment(), timeoutAfter(10)]);',
      errors: abandoned('`timeoutAfter(...)`', 'sendPayment'),
    },
    {
      code: 'const failAfter = (ms) => new Promise((resolve) => setTimeout(resolve, ms)).then(() => Promise.reject(new Error("t")));\nexport const run = () => Promise.race([sendPayment(), failAfter(10)]);',
      errors: abandoned('`failAfter(...)`', 'sendPayment'),
    },
  ],
});

tester.run('timeout-abandons-operation: functions declared without a body', rule, {
  valid: [
    'declare function deadline(ms: number): Promise<never>; export const run = () => Promise.race([sendPayment(), deadline(10)]);',
  ],
  invalid: [
    {
      code: `declare function sendPayment(): Promise<void>; ${REJECT_AFTER}export const run = () => Promise.race([sendPayment(), rejectAfter(10)]);`,
      errors: abandoned(REJECT_AFTER_CALL, 'sendPayment'),
    },
  ],
});
