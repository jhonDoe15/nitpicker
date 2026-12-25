import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { structuredCatchLoggingRule } from './structured-catch-logging.mts';

const tester = typescriptRuleTester();
const caught = (call: string) => `try { run(); } catch (error) { ${call}; }`;
const rules = (logger: string[]) => structuredCatchLoggingRule({ validation: [], logger });

function flagged(call: string, messageId: string) {
  return { code: caught(call), output: null, errors: [{ messageId }] };
}

tester.run(
  'structured-catch-logging for a logger that reads an err field',
  rules(['pino']),
  {
    valid: [caught("logger.error({ 'err': error }, 'failed')")],
    invalid: [],
  },
  { libraries: { validation: [], logger: ['pino'] } },
);

tester.run(
  'structured-catch-logging for a logger that takes the caught value',
  rules(['winston']),
  {
    valid: [
      caught("logger.error('failed', error)"),
      caught("logger.error('failed', error as Error)"),
      caught("logger.error('failed', { cause: error })"),
    ],
    invalid: [
      flagged("logger.error('failed', error.message)", 'caughtValueShape'),
      flagged("logger.error('failed', { ...error })", 'caughtValueShape'),
    ],
  },
  { libraries: { validation: [], logger: ['winston'] } },
);

tester.run(
  'structured-catch-logging for both logger shapes',
  rules(['pino', 'winston']),
  {
    valid: [
      caught("logger.error({ err: error }, 'failed')"),
      caught("logger.error('failed', error)"),
    ],
    invalid: [flagged("logger.error('failed', error.message)", 'caughtEitherShape')],
  },
  { libraries: { validation: [], logger: ['pino', 'winston'] } },
);
