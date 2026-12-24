import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-nested-client-retry.mts';

const SETUP =
  'import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; const client = new OpenAI({ apiKey });';
const RETRY = 'import pRetry from "p-retry";';
const CREATE = 'client.chat.completions.create({ model, messages })';

function attempting(attempt: string, failure: string) {
  return `${SETUP} async function run(messages) { let model = "a"; for (let attempt = 0; attempt < 3; attempt++) { try { ${attempt} } catch (error) { ${failure} } } }`;
}

function catching(failure: string) {
  return attempting(`return await ${CREATE};`, failure);
}

const errors = [{ messageId: 'nested' as const }];
const reported = (code: string) => ({ code, errors });

typescriptRuleTester().run('no-nested-client-retry: every form of client and condition', rule, {
  valid: [
    `${RETRY} import { Other } from "openai"; const client = new Other(); await pRetry(() => ${CREATE});`,
    `${RETRY} class OpenAI {} const client = new OpenAI(); await pRetry(() => ${CREATE});`,
    `${RETRY} import OpenAI from "openai"; import Anthropic from "@anthropic-ai/sdk"; import { SNSClient } from "@aws-sdk/client-sns"; const client = given ?? new OpenAI(); await pRetry(() => ${CREATE});`,
    `${RETRY} import OpenAI from "openai"; import { SNSClient } from "@aws-sdk/client-sns"; const one = new OpenAI(); const other = new SNSClient({}); const client = one ?? other; await pRetry(() => ${CREATE});`,
    `${RETRY} import OpenAI from "openai"; for (const client of clients) { await pRetry(() => ${CREATE}); }`,
    `${RETRY} import OpenAI from "openai"; class Chat { constructor(private readonly client: OpenAI) {} run(messages) { return pRetry(() => this.client.chat.completions.create({ messages })); } }`,
    `${RETRY} function run(messages) { return pRetry(() => this.client.chat.completions.create({ messages })); }`,
    `${RETRY} import OpenAI from "openai"; const client = made(); function made() { if (off) { return; } return new OpenAI(); } await pRetry(() => ${CREATE});`,
    `${RETRY} const client = shared.client; await pRetry(() => ${CREATE});`,
    `${SETUP} await pRetry(() => create({ model, messages }));`,
    catching('api[error.code](error); throw error;'),
    catching('(() => report(error))(); await sleep(1);'),
    catching('if (error.retryable ?? true) continue; throw error;'),
    catching('if (error.fatal) throw error; await sleep(1);'),
    catching('let fatal; fatal = check(error); if (fatal) throw error; await sleep(1);'),
    catching('if (`${error}` ) continue; throw error;'),
    catching('if (error.message ? true : false) continue; throw error;'),
    catching('switch (attempt) { case 1: throw error; } await sleep(1);'),
    `${SETUP} function worth(error) { if (error.status === 404) { return false; } } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => worth(error) });`,
    `${SETUP} function worth(error) { note(error); inspect.call(error); return true; } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => worth(error) });`,
    `${SETUP} function worth(error) { cancelAll(error); return true; } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => worth(error) });`,
    catching('if (error.status - 400 === 29) continue; throw error;'),
    catching('if (error instanceof errors.RateLimitError) continue; throw error;'),
    catching('if (error instanceof registry().RateLimitError) continue; throw error;'),
    catching('if ([[[[[429]]]]].includes(error.status)) continue; throw error;'),
    catching('if (typeof error === kind) continue; throw error;'),
    catching('if (typeof error.status === "string") continue; throw error;'),
    catching('if (error.status > limit) continue; throw error;'),
    catching('if (error.status & 1) continue; throw error;'),
    catching('if (error.message.includes(word)) continue; throw error;'),
    `import { AbortError } from "p-retry"; import OpenAI from "openai"; const client = new OpenAI(); await AbortError(() => ${CREATE});`,
    `import OpenAI from "openai"; const client = new OpenAI(); await lib.pRetry(() => ${CREATE});`,
    `${SETUP} let model = "a"; for (let i = 0; i < 3; i++) { try { await ${CREATE}; } finally { release(); } }`,
    attempting(
      `const answer = await ${CREATE}; return new parts.Reader(answer.text);`,
      'await sleep(1);',
    ),
    `${SETUP} let model = "a"; await pRetry(() => { switchKey(); return ${CREATE}; });`,
    `${SETUP} let model = "a"; for (let i = 0; i < 3; i++) { try { answer = await ${CREATE}; break; } catch (error) { switchKey(); } }`,
    `${SETUP} async function* run(messages) { for (let i = 0; i < 3; i++) { try { const answer = await ${CREATE}; yield* parts(answer); return; } catch (error) { await sleep(1); } } }`,
    `${RETRY} import { SNS, PublishCommand } from "@aws-sdk/client-sns"; const client = new SNS({}); await pRetry(() => client.send(new PublishCommand({ Message })));`,
    `${RETRY} import * as sdk from "openai"; import OpenAI from "openai"; const client = new sdk.OpenAI(); await pRetry(() => ${CREATE});`,
  ],
  invalid: [
    'import { SNSClient, PublishCommand, ThrottlingException } from "@aws-sdk/client-sns"; const sns = new SNSClient({}); async function run(messages) { let model = "a"; for (let attempt = 0; attempt < 3; attempt++) { try { return await sns.send(new PublishCommand({ Message })); } catch (error) { if (error instanceof ThrottlingException) continue; throw error; } } }',
    `${RETRY} import OpenAI from "openai"; class Chat { client = new OpenAI(); constructor(private readonly model: string) {} run(messages) { return pRetry(() => this.client.chat.completions.create({ model: this.model, messages })); } }`,
    catching('if (Boolean(error.status)) continue; throw error;'),
    catching('if (Boolean(isRateLimit(error))) continue; throw error;'),
    catching('if (Boolean()) continue; throw error;'),
    catching('if (error.rateLimit) continue; throw error;'),
    catching('if (error) continue; throw error;'),
    catching('if (!error) throw error; await sleep(1);'),
    catching(
      'let rateLimited; rateLimited = isRateLimit(error); if (rateLimited) continue; throw error;',
    ),
    catching('if (attempt > 0) { console.warn(error); } await sleep(1);'),
    catching('switch (attempt) { case 1: console.warn(error); } await sleep(1);'),
    catching('switch (error.status) { case 404: throw error; } await sleep(1);'),
    `${SETUP} function worth(error) { if (error.status === 404) { throw error; } return true; } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => worth(error) });`,
    catching('if (error.constructor.name === "RateLimitError") continue; throw error;'),
    catching(
      'let status = 0; let other; [other] = [1]; box.status = 1; status = error.status; if (status === 429) continue; throw error;',
    ),
    catching(
      'const a = error; const b = a.cause; const c = b.cause; const d = c.cause; const e = d.status; if (e === 429) continue; throw error;',
    ),
    catching('if ([, 429].includes(error.status)) continue; throw error;'),
    catching('if (error instanceof Error) continue; throw error;'),
    catching('if (!(error instanceof Error)) throw error; await sleep(1);'),
    catching('if (typeof error.status === "number") continue; throw error;'),
    catching('if (error.status < 500) throw error; await sleep(1);'),
    catching('if (error.status <= 499) throw error; await sleep(1);'),
    catching('if (error.status > 499) continue; throw error;'),
    catching('if (isRateLimit.test(error)) continue; throw error;'),
    catching('if (error.message) continue; throw error;'),
    catching('if (error.response?.status) continue; throw error;'),
    `${SETUP} let model = "a"; await pRetry(() => ${CREATE}, { minTimeout: 100, onRetry: note });`,
    `${SETUP} let model = "a"; await pRetry(() => ${CREATE}, { factor: 2 });`,
    attempting(
      `const answer = await ${CREATE}; return new Map([[answer.id, answer]]);`,
      'await sleep(1);',
    ),
    `${SETUP} async function run(messages) { for (let i = 0; i < 3; i++) { try { return await ${CREATE}; } catch (error) { if (error.status === 404) { throw markFailed(error); } await sleep(1); } } }`,
    `${SETUP} async function* run(messages) { for (let i = 0; i < 3; i++) { try { const answer = await ${CREATE}; yield answer; return; } catch (error) { await sleep(1); } } }`,
    `${SETUP} function worth(error) { if (error.status === 429) { return; } return true; } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => worth(error) });`,
    `${SETUP} let model = "a"; for (let i = 0; i < 3; i++) { try { answer = await ${CREATE}; break; } catch (error) { if (error.status === 404) throw markFailed(error); await sleep(1); } }`,
    catching('if ([null, true, 429].includes(error.status)) continue; throw error;'),
  ].map(reported),
});
