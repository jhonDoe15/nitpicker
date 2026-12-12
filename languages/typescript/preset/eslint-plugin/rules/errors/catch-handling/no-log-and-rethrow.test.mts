import tseslint from 'typescript-eslint';
import { configuredRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noLogAndRethrow } from './no-log-and-rethrow.mts';

const ruleTester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parser: tseslint.parser },
});

ruleTester.run('no-log-and-rethrow', noLogAndRethrow, {
  valid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.debug(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.info({ err: error }); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error('failed'); throw error; }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.error(error); return fallback(); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.error(error); if (retry) { throw error; } }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { throw error; logger.error(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.error(error); setTimeout(() => { throw error; }); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { console.log(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { logger.error(error); res.status(500).send(); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error('failed'); throw new Failure('x', { cause: other }); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { try { retry(); } catch { logger.error(error); } throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { controller.error(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { subscriber.error(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { audit.warn(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger['error'](error); throw error; }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { this.error(error); throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { attempts += 1; throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x', { [key]: error }); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x', { ...error }); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x', { reason: error }); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x', { 'reason': error }); }",
    },
  ],
  invalid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error(error); throw new Failure('x', { 'cause': error }); }",
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger.error({ err: error }, 'failed'); throw error; }",
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { console.warn('failed', error.message); throw new Failure('x', { cause: error }); }",
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: `try { run(); } catch (error) { logger.fatal(\`failed \${error}\`); throw new Failure(error); }`,
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { console.error(error); cleanup(); throw error as Error; }',
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "async function f() { try { run(); } catch (error) { await logger.error(error); throw new Failure('x', { cause: error }); } }",
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { run(); } catch (error) { logger?.warn(String(error)); throw Object.assign(new Error('x'), { cause: error }); }",
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { appLogger.error(error); throw error; }',
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { this.logger.warn(error); throw error; }',
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { req.log.error(error); throw error; }',
      errors: [{ messageId: 'logAndRethrow' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { run(); } catch (error) { LOG.fatal(error); throw error; }',
      errors: [{ messageId: 'logAndRethrow' }],
    },
  ],
});
