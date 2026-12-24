import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-nested-client-retry.mts';

const tester = typescriptRuleTester();
const OPENAI = 'import OpenAI from "openai"; const client = new OpenAI({ apiKey: key });';
const QUIET = 'import OpenAI from "openai"; const client = new OpenAI({ maxRetries: 0 });';
const CLAUDE = 'import Anthropic from "@anthropic-ai/sdk"; const claude = new Anthropic();';
const AWS =
  'import { SNSClient, PublishCommand, SubscribeCommand } from "@aws-sdk/client-sns"; const sns = new SNSClient({});';
const RETRY = 'import pRetry, { AbortError } from "p-retry";';
const ASYNC_RETRY = 'import retry from "async-retry";';
const BACKOFF = 'import { backOff } from "exponential-backoff";';
const CREATE = 'client.chat.completions.create({ model, messages })';
const RETRIED = `await pRetry(() => ${CREATE}, { retries: 3 });`;
const SLEEP = 'await sleep(1000 * attempt);';
const NAMED_CHECK = `const isRetryable = error.status >= 500; if (!isRetryable) { throw error; } ${SLEEP}`;

function loop(attempt: string, failure: string, head = 'let attempt = 1; attempt <= 3; attempt++') {
  return `async function run(model, messages) { for (${head}) { try { ${attempt} } catch (error) { ${failure} } } }`;
}

const model = (outer: string, call = 'client.chat.completions.create') => [
  {
    messageId: 'nested' as const,
    data: { call, outer, attempts: 'two retries', option: 'maxRetries', off: 'maxRetries: 0' },
  },
];
const aws = (outer: string, call = 'sns.send') => [
  {
    messageId: 'nested' as const,
    data: {
      call,
      outer,
      attempts: 'at least three attempts',
      option: 'maxAttempts',
      off: 'maxAttempts: 1',
    },
  },
];
const LOOP = 'this retry loop';
const P_RETRY = '`pRetry`';
const RETURNED = `return await ${CREATE};`;

tester.run('no-nested-client-retry', rule, {
  valid: [
    `${QUIET} ${RETRY} ${RETRIED}`,
    `${OPENAI} ${RETRY} await pRetry(() => client.chat.completions.create({ model }, { maxRetries: 0 }));`,
    `${OPENAI} ${RETRY} await pRetry(() => client.chat.completions.create({ model }, options));`,
    `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { retries: 0 });`,
    `${OPENAI} ${BACKOFF} await backOff(() => ${CREATE}, { numOfAttempts: 1 });`,
    `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, options);`,
    `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { ...options });`,
    `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { onFailedAttempt: report });`,
    `${OPENAI} await ${CREATE};`,
    `${OPENAI} async function run() { return ${CREATE}; }`,
    `${OPENAI} import { pRetry } from "./retry"; ${RETRIED}`,
    `${OPENAI} ${RETRY} await pRetry(load, () => ${CREATE});`,
    `import OpenAI from "openai"; ${RETRY} const client = new OpenAI(options); ${RETRIED}`,
    `import OpenAI from "openai"; ${RETRY} const client = new OpenAI({ ...options }); ${RETRIED}`,
    `import { client } from "./client"; import OpenAI from "openai"; ${RETRY} ${RETRIED}`,
    `import OpenAI from "openai"; ${RETRY} async function run(client: OpenAI) { ${RETRIED} }`,
    `import OpenAI from "openai"; ${RETRY} let client = new OpenAI(); client = new OpenAI({ baseURL }); ${RETRIED}`,
    `import OpenAI from "openai"; ${RETRY} const [client] = [new OpenAI()]; ${RETRIED}`,
    `import OpenAI from "openai"; ${RETRY} class A { client = new OpenAI(); constructor(own) { this.client = own; } run() { return pRetry(() => this.client.responses.create({ model })); } }`,
    `import OpenAI from "./openai"; const client = new OpenAI(); ${RETRY} ${RETRIED}`,
    `${OPENAI} ${RETRY} await pRetry(() => client.files.retrieve(id));`,
    `${OPENAI} ${RETRY} await pRetry(() => client.chat.completions.parse({ model }));`,
    `${OPENAI} ${RETRY} await pRetry(async () => { const answer = await ${CREATE}; return JSON.parse(answer.choices[0].message.content); });`,
    `${OPENAI} ${RETRY} await pRetry(async () => { const answer = await ${CREATE}; if (!answer.choices.length) { throw new Error("empty"); } return answer; });`,
    `${OPENAI} ${RETRY} await pRetry(async () => { const stream = await ${CREATE}; for await (const part of stream) { text += part; } return text; });`,
    `${OPENAI} ${RETRY} await pRetry(async () => { try { return await ${CREATE}; } catch { return null; } });`,
    `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => error.code === "conflict" });`,
    `${OPENAI} ${RETRY} await pRetry(async () => { try { return await ${CREATE}; } catch (error) { throw new AbortError(error); } });`,
    `${OPENAI} ${RETRY} await pRetry(async () => { try { return await ${CREATE}; } catch (error) { if (error.status === 404) throw error; throw new AbortError(error); } });`,
    `${OPENAI} ${ASYNC_RETRY} await retry(async (bail) => { try { return await ${CREATE}; } catch (error) { bail(error); throw error; } });`,
    `${OPENAI} ${loop(RETURNED, 'throw error;')}`,
    `${OPENAI} ${loop(RETURNED, 'if (error.status === 404) { await sleep(1); continue; } throw error;')}`,
    `${OPENAI} ${loop(RETURNED, `if (!isPending(error)) { throw error; } ${SLEEP}`)} function isPending(error) { return error.code === "pending"; }`,
    `${OPENAI} ${loop(`await ${CREATE};`, SLEEP)}`,
    `${OPENAI} ${loop(`const answer = await ${CREATE}; if (answer.ok) { return answer; }`, SLEEP)}`,
    `${OPENAI} ${loop('return await client.chat.completions.create({ model: models[attempt] });', SLEEP)}`,
    `${OPENAI} ${loop(RETURNED, 'if (error.status === 429) { model = fallback; continue; } throw error;')}`,
    `${OPENAI} ${loop(RETURNED, 'messages.push({ role: "user", content: String(error) });')}`,
    `${OPENAI} async function run() { for (const model of models) { try { ${RETURNED} } catch (error) { ${SLEEP} } } }`,
    `import OpenAI from "openai"; let current = 0; async function run() { for (let attempt = 0; attempt < keys.length; attempt++) { const apiKey = keys[current]; const client = new OpenAI({ apiKey }); try { ${RETURNED} } catch (error) { if (error.status === 429) { current = current + 1; continue; } throw error; } } }`,
    `import OpenAI from "openai"; class A { client = new OpenAI(); model = "a"; async run() { for (let attempt = 0; attempt < 3; attempt++) { try { return await this.client.responses.create({ model: this.model }); } catch (error) { this.model = "b"; } } } }`,
    `${AWS} ${RETRY} await pRetry(() => sns.send(new SubscribeCommand({ Bucket, Key })), { retries: 5 });`,
    `${AWS} ${RETRY} await pRetry(() => sns.send(command), { retries: 5 });`,
    `import { SNSClient, PublishCommand } from "@aws-sdk/client-sns"; ${RETRY} const sns = new SNSClient({ maxAttempts: 1 }); await pRetry(() => sns.send(new PublishCommand({ Bucket, Key })));`,
    `${AWS} ${RETRY} await pRetry(() => socket.send(new PublishCommand({ Bucket, Key })));`,
  ],
  invalid: [
    { code: `${OPENAI} ${RETRY} ${RETRIED}`, errors: model(P_RETRY) },
    { code: `${OPENAI} ${RETRY} await pRetry(() => ${CREATE});`, errors: model(P_RETRY) },
    {
      code: `${OPENAI} ${RETRY} const options = { retries: 4, onFailedAttempt: (error) => { console.warn(error); } }; await pRetry(async () => { console.log("asking"); const answer = await ${CREATE}; return answer.choices[0].message.content.trim(); }, options);`,
      errors: model(P_RETRY),
    },
    { code: `${OPENAI} ${ASYNC_RETRY} await retry(() => ${CREATE});`, errors: model('`retry`') },
    { code: `${OPENAI} ${BACKOFF} await backOff(() => ${CREATE});`, errors: model('`backOff`') },
    {
      code: `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => error.status === 429 });`,
      errors: model(P_RETRY),
    },
    {
      code: `${OPENAI} ${RETRY} await pRetry(() => ${CREATE}, { onFailedAttempt: (error) => { if (!isRateLimitError(error)) { throw new AbortError(error); } } });`,
      errors: model(P_RETRY),
    },
    {
      code: `${CLAUDE} ${RETRY} const retryable = (error) => [429, 503].includes(error.status); await pRetry(async () => { try { const answer = await claude.messages.create({ model }); return JSON.parse(answer.content[0].text); } catch (error) { if (retryable(error)) { throw error; } throw new AbortError(error); } });`,
      errors: model(P_RETRY, 'claude.messages.create'),
    },
    {
      code: `import { OpenAI } from "openai"; ${RETRY} let client: OpenAI | null = null; function getClient() { if (!client) { client = new OpenAI({ apiKey }); } return client; } await pRetry(() => getClient().embeddings.create({ input }));`,
      errors: model(P_RETRY, 'getClient().embeddings.create'),
    },
    {
      code: `import OpenAI from "openai"; ${RETRY} class A { private client: OpenAI; constructor() { this.client = new OpenAI({ apiKey }); } run() { return pRetry(() => this.client.responses.create({ model })); } }`,
      errors: model(P_RETRY, 'this.client.responses.create'),
    },
    { code: `${OPENAI} ${loop(RETURNED, SLEEP)}`, errors: model(LOOP) },
    {
      code: `${OPENAI} ${loop(RETURNED, `if (attempt === 3) { throw error; } ${SLEEP}`)}`,
      errors: model(LOOP),
    },
    {
      code: `${OPENAI} ${loop(RETURNED, 'if (error.status === 429 && attempt < 3) { await sleep(1); continue; } throw error;')}`,
      errors: model(LOOP),
    },
    {
      code: `${OPENAI} ${loop(`const answer = await ${CREATE}; return JSON.parse(answer.text);`, NAMED_CHECK)}`,
      errors: model(LOOP),
    },
    {
      code: `${OPENAI} ${loop(RETURNED, `if (/too many requests/i.test(error.message)) { ${SLEEP} } else { throw error; }`)}`,
      errors: model(LOOP),
    },
    {
      code: `${OPENAI} async function run() { let attempt = 0; while (true) { try { answer = await ${CREATE}; break; } catch (error) { attempt++; switch (error.status) { case 429: ${SLEEP} break; default: throw error; } } } }`,
      errors: model(LOOP),
    },
    {
      code: `${AWS} ${RETRY} await pRetry(() => sns.send(new PublishCommand({ Bucket, Key })), { retries: 3 });`,
      errors: aws(P_RETRY),
    },
    {
      code: `${AWS} ${loop('const command = new PublishCommand({ Bucket, Key }); return await sns.send(command);', SLEEP)}`,
      errors: aws(LOOP),
    },
    {
      code: `${AWS} ${loop('return await sns.send(new SubscribeCommand({ Bucket, Key }));', 'if (error.name === "ThrottlingException") { await sleep(1); continue; } throw error;')}`,
      errors: aws(LOOP),
    },
  ],
});
