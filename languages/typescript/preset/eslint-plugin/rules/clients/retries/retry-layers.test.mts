import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-nested-client-retry.mts';

const tester = typescriptRuleTester();
const SETUP =
  'import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; const client = new OpenAI({ apiKey });';
const BACKOFF = 'import { backOff } from "exponential-backoff"; import retry from "async-retry";';
const AWS = 'import * as aws from "@aws-sdk/client-lambda";';
const LAMBDA =
  'import { LambdaClient, UpdateFunctionConfigurationCommand } from "@aws-sdk/client-lambda"; const lambda = new LambdaClient({});';
const BEDROCK =
  'import { BedrockRuntimeClient, ConverseCommand } from "@aws-sdk/client-bedrock-runtime";';
const CREATE = 'client.chat.completions.create({ model, messages })';
const PARSED = `const answer = await ${CREATE}; return JSON.parse(answer.choices[0].message.content);`;

function loop(attempt: string, failure: string, before = '') {
  return `${SETUP} async function run(messages) { let model = "a"; for (let attempt = 0; attempt < 3; attempt++) { ${before} try { ${attempt} } catch (error) { ${failure} } } }`;
}

function catching(failure: string) {
  return loop(PARSED, failure);
}

function wrapped(options: string, attempt = CREATE) {
  return `${SETUP} let model = "a"; await pRetry(() => ${attempt}, { ${options} });`;
}

const errors = [{ messageId: 'nested' as const }];
const reported = (code: string) => ({ code, errors });

tester.run('no-nested-client-retry: which failures the outer retry repeats', rule, {
  valid: [
    catching('if (error.status === 429 || error.status >= 500) { throw error; }'),
    catching(
      'if (new Set([429, 500, 502, 503, 504, 529]).has(error.status)) throw error; await sleep(1);',
    ),
    catching('if (error.status === 429) return askAnother(messages); throw error;'),
    catching('if (error.code === "slow" && delay < 500) { continue; } throw error;'),
    catching(
      'if (!isBadJson(error)) throw error; } } } function isBadJson(error) { console.warn(String(error).slice(0, 500)); return error instanceof SyntaxError; { {',
    ),
    catching('if (isTransient(error)) { continue; } throw error;'),
    catching('if (error.status === 404) { continue; } throw error;'),
    wrapped(
      'shouldRetry: ({ error }) => !(error instanceof OpenAI.RateLimitError || error instanceof OpenAI.InternalServerError)',
    ),
    wrapped('shouldRetry: ({ error }) => error.status !== 429 && error.code === "conflict"'),
    wrapped('shouldRetry: isWorthIt'),
    wrapped(
      'onFailedAttempt: async (error) => { if (!(error instanceof SyntaxError)) throw error; await sleep(500); }',
    ),
    `${SETUP} await pRetry(async () => { try { ${PARSED} } catch (error) { if (error.status === 429 || error.status >= 500) throw new pRetry.AbortError(error); throw error; } });`,
    `${SETUP} ${BACKOFF} await retry(async (bail) => { try { ${PARSED} } catch (error) { if (error.status === 429 || error.status >= 500) { bail(error); return; } throw error; } });`,
    `${SETUP} ${BACKOFF} await backOff(() => ${CREATE}, { retry: (error) => error.code === "conflict" });`,
    `${LAMBDA} for (let attempt = 0; attempt < 3; attempt++) { try { await lambda.send(new UpdateFunctionConfigurationCommand({ FunctionName })); break; } catch (error) { if (!["ResourceConflictException", "TooManyRequestsException"].includes(error.name)) throw error; await sleep(1); } }`,
    catching(
      'switch (error.status) { case 429: case 500: case 502: case 503: case 504: case 529: throw error; default: await sleep(1); }',
    ),
    catching('try { note(error); } catch { return; } if (error.status === 404) throw error;'),
  ],
  invalid: [
    catching(
      'const status = error?.status ?? error?.statusCode; if ((status === 429 || status === 503) && attempt < 2) { await sleep(1); continue; } throw error;',
    ),
    catching(
      'const retryable = [429, 500, 502, 503, 504, 529].includes(error.status); if (!retryable) throw error;',
    ),
    catching(
      'if (typeof error === "object" && error !== null && "status" in error && error.status === 529) { continue; } throw error;',
    ),
    catching('if (error instanceof OpenAI.APIError && 500 <= error.status) continue; throw error;'),
    catching(
      'const texts = [/rate.?limit/i, "rate_limit"]; if (texts.some((text) => error.message.match(text))) continue; throw error;',
    ),
    catching('if (`${error}`.includes(`HTTP 502`)) { continue; } else { throw error; }'),
    catching('if (error.$metadata?.httpStatusCode === 504) continue; throw error;'),
    catching(
      'if (!mayRepeat(error)) throw error; } } } function mayRepeat(failure) { if (failure instanceof OpenAI.RateLimitError) { return true; } return false; { {',
    ),
    catching('if (this.isRateLimited(error)) { continue; } throw error;'),
    catching(
      'switch (error.status) { case 400: throw error; case 429: case 503: await sleep(1); break; default: throw error; }',
    ),
    loop(`return await ${CREATE};`, 'if (error.status === 401) throw error; await sleep(1);'),
    loop(
      `try { return await ${CREATE}; } catch (inner) { if (inner.status === 404) return null; throw inner; }`,
      'if (error.status !== 429) throw error;',
    ),
    wrapped('shouldConsumeRetry: ({ error }) => error.status === 429'),
    `${SETUP} ${BACKOFF} await backOff(() => ${CREATE}, { retry: (error, attempt) => attempt < 4 && error.status === 429 });`,
  ].map(reported),
});

tester.run('no-nested-client-retry: what an attempt sends', rule, {
  valid: [
    `${SETUP} await pRetry((attempt) => client.chat.completions.create({ model: attempt > 1 ? "b" : "a" }));`,
    wrapped('onFailedAttempt: () => { model = "b"; }'),
    catching('if (error.status === 429) { rotateKey(); continue; } throw error;'),
    catching('if (error.status === 429) { Object.assign(messages, more); continue; } throw error;'),
    catching(
      'if (error.status === 429) { [model, spare] = [spare, model]; continue; } throw error;',
    ),
    catching('if (error.status === 429) { shorten(messages); continue; } throw error;'),
    catching(
      'if (error.status === 429) { smaller(); continue; } throw error; } } function smaller() { model = "b"; } { {',
    ),
    loop(
      'return await client.responses.create({ model: picked });',
      'if (error.status === 429) continue; throw error;',
      'const picked = router.pickModel();',
    ),
    'import OpenAI from "openai"; import pRetry from "p-retry"; const get = () => new OpenAI({ apiKey: nextKey() }); await pRetry(() => get().responses.create({ model }));',
    'import OpenAI from "openai"; class A { client = new OpenAI(); async run() { for (let i = 0; i < 3; i++) { try { return await this.client.responses.create({ model: this.model }); } catch (error) { if (error.status !== 429) throw error; this.smaller(); } } } smaller() { this.model = "b"; } }',
    loop(
      `const answer = await ${CREATE}; const text = answer.choices[0].message.content; if (!text) continue; return text;`,
      'await sleep(1);',
    ),
    `${SETUP} async function* run() { while (true) { try { const events = await client.responses.create({ model, stream: true }); yield* events; return; } catch (error) { await sleep(1); } } }`,
    loop(
      'const events = await client.responses.create({ stream: true }); for await (const event of events) { text += event; } return text;',
      'if (error.type !== "overloaded_error") throw error;',
    ),
    wrapped(
      'retries: 2',
      'client.audio.transcriptions.create({ model, file: fs.createReadStream(path) })',
    ),
    wrapped('retries: 2', 'client.responses.create({ input: createReadStream(path) })'),
    `${SETUP} await pRetry(async () => client.embeddings.create({ input: await fetchText(url) }));`,
    `${SETUP} await pRetry(async () => { const rows = await repo.find(id); return client.embeddings.create({ input: rows }); });`,
    wrapped(
      'retries: 2',
      'client.responses.create({ model }, { signal: AbortSignal.timeout(2000) })',
    ),
    `${SETUP} client.maxRetries = 0; await pRetry(() => ${CREATE});`,
    `${BEDROCK} import pRetry from "p-retry"; process.env.AWS_MAX_ATTEMPTS = "1"; const bedrock = new BedrockRuntimeClient({}); await pRetry(() => bedrock.send(new ConverseCommand({ modelId })));`,
    `${BEDROCK} import pRetry from "p-retry"; const bedrock = new BedrockRuntimeClient({ retryMode: "adaptive" }); await pRetry(() => bedrock.send(new ConverseCommand({ modelId })));`,
    `${BEDROCK} import pRetry from "p-retry"; const bedrock = new BedrockRuntimeClient({ retryStrategy }); await pRetry(() => bedrock.send(new ConverseCommand({ modelId })));`,
    `${BEDROCK} import pRetry from "p-retry"; const bedrock = new BedrockRuntimeClient({}); await pRetry(() => bedrock.responses.create({ modelId }));`,
    `${SETUP} await pRetry(() => client.send(new ConverseCommand({ modelId })));`,
    `${BEDROCK} import pRetry from "p-retry"; const bedrock = new BedrockRuntimeClient({}); await pRetry(() => bedrock.send(new Message({ modelId })));`,
    `${SETUP} await pRetry(() => client.responses.create(...args));`,
    `${SETUP} class A { constructor(private other: OpenAI) {} set() { this.other = new OpenAI(); } run() { return pRetry(() => this.other.responses.create({ model })); } }`,
    `${SETUP} function again() { return again(); } await pRetry(() => again().responses.create({ model }));`,
    `${SETUP} const either = flag ? client : other; await pRetry(() => either.responses.create({ model }));`,
    `${SETUP} let mixed = null; mixed = client; mixed = load(); await pRetry(() => mixed.responses.create({ model }));`,
    `${SETUP} await pRetry(() => ${CREATE}, () => ({ retries: 3 }));`,
    `${AWS} import pRetry from "p-retry"; await pRetry(() => aws.send(new ConverseCommand({ modelId })));`,
  ],
  invalid: [
    'import { AzureOpenAI } from "openai"; import pRetry from "p-retry"; let client; client ??= new AzureOpenAI({}); await pRetry(() => client.images.generate({ prompt }));',
    'import OpenAI from "openai"; import pRetry from "p-retry"; let cached = null; function get() { if (cached) return cached; cached = new OpenAI(); return cached; } await pRetry(() => get().responses.create({ model }));',
    'import OpenAI from "openai"; import pRetry from "p-retry"; class A { get() { return pRetry(() => (this.client ?? new OpenAI()).responses.create({ model })); } client = new OpenAI(); }',
    `${BEDROCK} import pRetry from "p-retry"; const bedrock = new BedrockRuntimeClient({ region }); await pRetry(() => bedrock.send(new ConverseCommand({ modelId })));`,
    catching(
      'if (error.status === 429 && attempt < 2) { report(model); continue; } return fallback(messages);',
    ),
    catching('if (error.status === 429) { client = null; continue; } throw error;'),
    `${SETUP} await pRetry(async () => { const answer = await ${CREATE}; return new Map([[model, answer]]); });`,
    `${SETUP} const go = async () => { do { try { answer = await ${CREATE}; break; } catch { await sleep(1); } } while (true); };`,
  ].map(reported),
});

const RATE = 'if (error.status !== 429) throw error;';

tester.run('no-nested-client-retry: what happens out of sight', rule, {
  valid: [
    catching('assertRetryable(error); await sleep(1);'),
    catching('if (error.status) process.exit(1);'),
    catching(
      'stopOnService(error); } } } function stopOnService(e) { if (e.status === 429 || e.status >= 500) throw e; } { { {',
    ),
    catching('if (classify(error) === "transient") throw error; await sleep(1);'),
    catching(
      'switch (classify(error)) { case "transient": throw error; default: await sleep(1); }',
    ),
    catching('if (error.type === "server_error") throw error; await sleep(1);'),
    catching('if (error.constructor.name.startsWith("API")) throw error; await sleep(1);'),
    catching('if (/^[45]\\d\\d$/.test(String(error.status))) throw error; await sleep(1);'),
    catching(
      'if (Math.floor(error.status / 100) === 5 || error.status === 429) throw error; await sleep(1);',
    ),
    catching('if (error instanceof AnswerServiceError) continue; throw error;'),
    catching(
      'if (mayRepeat(error, false)) continue; throw error; } } } function mayRepeat(e, overload) { return e.code === "x" || (overload && e.status === 429); } { { {',
    ),
    loop(`return await ${CREATE};`, 'attempt = error.status ? 3 : 0;'),
    `${SETUP} let last; for (let i = 0; i < 3; i++) { try { answer = await ${CREATE}; break; } catch (error) { last = error; } if (last.status === 429) throw last; }`,
    `${SETUP} let again = true; while (again) { try { answer = await ${CREATE}; break; } catch (error) { again = error.code === "ECONNRESET"; } }`,
    wrapped('onFailedAttempt: (error) => throwIfService(error)'),
    wrapped('onFailedAttempt: (error) => { throwIfService(error); }'),
    wrapped('shouldRetry: isNotRateLimited'),
    `${SETUP} await pRetry(async () => { try { ${PARSED} } catch (error) { throw error.status ? new AbortError(error) : error; } });`,
    `${SETUP} await pRetry(async () => { try { ${PARSED} } catch (error) { const stop = new AbortError(error); throw stop; } });`,
    catching(`${RATE} delete messages.extra;`),
    catching(`${RATE} messages.dropOldest();`),
    catching(`${RATE} used.add(model);`),
    loop(
      'return await client.responses.create({ model: MODELS.find((each) => !messages.has(each)) });',
      `${RATE} const left = messages.add(1);`,
    ),
    catching(`${RATE} cheaper(messages); } } } function cheaper(s) { s.model = "b"; } { { {`),
    `${SETUP} let index = 0; function current() { return MODELS[index]; } for (let i = 0; i < 3; i++) { try { answer = await client.responses.create({ model: current() }); break; } catch (error) { ${RATE} index += 1; } }`,
    `import OpenAI from "openai"; class A { client = new OpenAI(); get model() { return MODELS[this.index]; } async run() { for (let i = 0; i < 3; i++) { try { return await this.client.responses.create({ model: this.model }); } catch (error) { ${RATE} this.index += 1; } } } }`,
    loop(
      'const stream = await client.responses.create({ stream: true }); return await collect(stream);',
      'if (error.type !== "overloaded_error") throw error;',
    ),
    loop(
      `const answer = await ${CREATE}; return answer.text.split("|").map(parseLine);`,
      'await sleep(1);',
    ),
    loop(`const answer = await ${CREATE}; return new Date(answer.text);`, 'await sleep(1);'),
    `${SETUP} function deep(e) { return deep(e.a) || deep(e.b) || deep(e.c) || deep(e.d) || deep(e.f); } await pRetry(() => ${CREATE}, { shouldRetry: ({ error }) => deep(error) });`,
  ],
  invalid: [
    catching(
      `${RATE} logger.warn(describe(error)); await new Promise((done) => setTimeout(done, 1));`,
    ),
    catching(
      `${RATE} resetClient(); } } } let spare; function resetClient() { spare = null; } { { {`,
    ),
    `${SETUP} let delay = 1; for (let i = 0; i < 3; i++) { try { answer = await ${CREATE}; break; } catch (error) { ${RATE} delay = Math.min(delay * 2, 9); } await sleep(delay); }`,
    catching('if (error.type !== "rate_limit_error") throw error;'),
    loop(
      `const answer = await ${CREATE}; return answer.text.split("|").filter(Boolean);`,
      'await sleep(1);',
    ),
    `${SETUP} await pRetry(async () => { try { ${PARSED} } catch (error) { ${RATE.replace('throw error', 'throw new AbortError(error)')} throw new Error("busy"); } });`,
  ].map(reported),
});
