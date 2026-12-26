import { typescriptRuleTester } from '../eslint-plugin/test-support/rule-tester.mts';

const tester = typescriptRuleTester();

const VALUE_MESSAGE = `Pass the caught value itself to the logger, for example logger.error('message', error), not its message or a template string.`;
const EITHER_MESSAGE = `Log a caught value as logger.<level>({ err: error, ...context }, message), or pass the caught value itself, for example logger.error('message', error).`;
const ERR_MESSAGE = 'Log a caught value as logger.<level>({ err: error, ...context }, message).';

function inCatch(call: string) {
  return `try { run(); } catch (e) { ${call}; }`;
}

const CAUGHT_VALUE_FORMS = [
  inCatch("logger.error('failed', e)"),
  inCatch('logger.error(e)'),
  inCatch("logger.error('failed', { error: e })"),
  inCatch("logger.warn('failed', { cause: e, scope: 'import' })"),
  inCatch("logger.error({ error: e }, 'failed')"),
  inCatch("logger.error('failed', e as Error)"),
  inCatch("const failure = e; logger.error('failed', failure)"),
];
const MESSAGE_ONLY_FORMS = [
  inCatch('logger.error(`failed ${e.message}`)'),
  inCatch("logger.error('failed', e.message)"),
  inCatch("logger.error('failed', { error: e.message })"),
  inCatch("const message = e instanceof Error ? e.message : 'x'; logger.error('failed', message)"),
  inCatch("logger.error('failed ' + String(e))"),
];

for (const library of ['winston', 'log4js', 'loglevel', 'consola', 'tslog', 'roarr', 'signale']) {
  tester.run(
    `structured-catch-logging with ${library}`,
    {
      valid: CAUGHT_VALUE_FORMS,
      invalid: MESSAGE_ONLY_FORMS.map((code) => ({
        code,
        errors: [{ message: VALUE_MESSAGE }],
      })),
    },
    { libraries: { validation: [], logger: [library] } },
  );
}

tester.run(
  'structured-catch-logging with pino or bunyan',
  {
    valid: [inCatch("logger.error({ err: e }, 'failed')")],
    invalid: [
      { code: inCatch("logger.error({ error: e }, 'failed')"), errors: [{ message: ERR_MESSAGE }] },
      {
        code: inCatch("logger.error('failed', e)"),
        output: inCatch("logger.error({ err: e }, 'failed')"),
        errors: [{ message: ERR_MESSAGE }],
      },
    ],
  },
  { libraries: { validation: [], logger: ['bunyan'] } },
);

tester.run(
  'structured-catch-logging in a project with no logger library',
  {
    valid: [
      inCatch("logger.error({ err: e }, 'failed')"),
      inCatch("this.logger.warn('Failed to publish', e)"),
    ],
    invalid: [
      { code: inCatch('logger.warn(`failed: ${e}`)'), errors: [{ message: EITHER_MESSAGE }] },
      { code: inCatch("logger.warn('failed', e.message)"), errors: [{ message: EITHER_MESSAGE }] },
    ],
  },
  { libraries: { validation: [], logger: [] } },
);

tester.run('structured-catch-logging without library facts', {
  valid: [inCatch("logger.error({ err: e }, 'failed')")],
  invalid: [
    {
      code: inCatch("logger.error('failed', e)"),
      output: inCatch("logger.error({ err: e }, 'failed')"),
      errors: [{ message: ERR_MESSAGE }],
    },
  ],
});

for (const logger of [
  ['winston', 'pino'],
  ['pino', 'winston'],
]) {
  tester.run(
    `structured-catch-logging with ${logger.join(' and ')}`,
    {
      valid: [inCatch("logger.error({ err: e }, 'failed')"), inCatch("logger.error('failed', e)")],
      invalid: [
        {
          code: inCatch('logger.error(`failed ${e.message}`)'),
          errors: [{ message: EITHER_MESSAGE }],
        },
      ],
    },
    { libraries: { validation: [], logger } },
  );
}
