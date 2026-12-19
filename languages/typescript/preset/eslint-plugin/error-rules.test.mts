import tseslint from 'typescript-eslint';
import { configuredRuleTester, ruleModule } from './test-support/rule-tester.mts';
import { rule as noSilentCatch } from './rules/errors/no-silent-catch.mts';
import { rule as preserveErrorCause } from './rules/errors/preserve-error-cause.mts';
import { rule as structuredCatchLogging } from './rules/errors/structured-catch-logging.mts';
import { withoutFixes } from '../eslint-config/rule-hints.mts';

const ruleTester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parser: tseslint.parser },
});

ruleTester.run('no-silent-catch', noSilentCatch, {
  valid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn('using fallback'); return toFailure(error); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { throw error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { return { ok: true, value: execute() }; } catch (error) { return { ok: false, error }; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { throw new FeatureError('failed', { cause: error }); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function parse(text) { try { return JSON.parse(text); } catch { return { kind: 'malformed-json' }; } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error({ err: error }, 'failed'); throw error; }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { failures.push(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { lastError = error; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { if (error.code === 'ENOENT') { create(); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { next(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { console.error(error); res.status(500).json({ ok: false }); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn('failed'); res.sendStatus(500); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { console.error(error); process.exit(1); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'new Promise((resolve, reject) => { try { run(); } catch { reject(); } });',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { return report(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { if (retry) { throw error; } }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { const detail = error.message; record(detail); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn('x'); const wrapped = new Failure(error); return wrapped; }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch ({ message }) { record(message); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { replies.postMessage({ id, failure: String(error) }); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: `for (const f of files) { try { run(f); } catch (e) { errors.push(\`\${f}: \${e}\`); continue; } }`,
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { state.error = String(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'function read() { try { return load(); } catch (error) { return String(error); } }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: `try { execute(); } catch (error) { cb(\`\${error}\`); }`,
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'function read() { try { return load(); } catch (error) { logger.warn(error); return String(error); } }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { notify(error.message); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { audit.warn(error?.message, { error }); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { subscriber.error(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { controller.error(error); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { ok = false; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { failed++; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { failed += 1; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { process.exitCode = 1; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { this.failed = true; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { state.failures.count = 1; }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return new Response('x', { status: 500 }); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'function read() { try { return load(); } catch { return new Failure(); } }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { cb(new Error('x')); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { subscriber.error(new Error('x')); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return err('bad'); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return Result.fail('bad'); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return left('bad'); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return rejected('bad'); } }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { core.setFailed('x'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { ctx.throw(500); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { reply.code(500).send(); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { res.setStatus(500); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { res.setStatusCode(500); }',
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { res.serverError(); }',
    },
  ],
  invalid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch { useFallback(); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'function read() { try { return load(); } catch { return undefined; } }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { useFallback(); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn('using fallback'); }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error({ err: error }, 'failed'); }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { void error; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { console.error(error); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { console.log(error.message); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { String(error); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: `try { execute(); } catch (error) { logger.info(\`failed: \${error}\`); }`,
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'function read() { try { return load(); } catch (error) { return {}; } }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { logger.error(error); setTimeout(() => { throw new Error(); }); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn('x', error.message); return null; }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch {}',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { class Local { run() { throw new Error(); } } }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { appLogger.warn(error?.message, { error }); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { void String(error); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { logger.warn(String(error)); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: `try { execute(); } catch (error) { log.info(\`failed: \${error}\`); }`,
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { this.logger.error(error.message); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { LOG.error(error); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error(new Error('x')); }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { req.log.warn('x', new Error('x')); }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { let count = 0; count++; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { const row = {}; row.failed = true; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { const [first] = []; first.seen = true; }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { items.forEach(() => { failed = true; }); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return compute('bad'); } }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "function read() { try { return load(); } catch { return format('x'); } }",
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { reply.code(status); }',
      errors: [{ messageId: 'silent' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: 'try { execute(); } catch (error) { cb(new Date()); }',
      errors: [{ messageId: 'silent' }],
    },
  ],
});
ruleTester.run('structured-catch-logging', withoutFixes(ruleModule(structuredCatchLogging)), {
  valid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: "const prefix = 'load'; try { load(); } catch (error) { logger.error({ err: error, operation: prefix }, 'failed'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { load(); } catch (error) { let pending; const { code } = error; const { size } = other; const alias = error; logger.error({ err: alias, code, size, pending }, 'failed'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error({ err: error, operation: 'execute' }, 'failed'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.warn({ err: toError(error) }, 'degraded'); }",
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "logger.error({ error: 'business-state' }, 'business failure');",
    },
  ],
  invalid: [
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error(error, 'failed'); }",
      errors: [{ messageId: 'caughtErrorShape' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error({ error }, 'failed'); }",
      errors: [{ messageId: 'caughtErrorShape' }],
    },
    {
      filename: '/repo/src/main/feature.ts',
      code: "try { execute(); } catch (error) { logger.error({ err: error }, { operation: 'execute' }, 'failed'); }",
      errors: [{ messageId: 'caughtErrorShape' }],
    },
  ],
});
ruleTester.run(
  'keep caught causes in the Pino serializer',
  withoutFixes(ruleModule(structuredCatchLogging)),
  {
    valid: [
      "try { load(); } catch (error) { logger.warn({ err: error }, 'failed'); }",
      "try { load(); } catch (error) { const fields = { err: error, category: 'network' }; logger.error(fields, 'failed'); }",
    ],
    invalid: [
      {
        code: "try { load(); } catch (error) { const message = error instanceof Error ? error.message : 'failed'; logger.warn({ error: message }, 'failed'); }",
        errors: [{ messageId: 'caughtErrorShape' }],
      },
      {
        code: "try { load(); } catch (error) { logger.warn({ err: error.message }, 'failed'); }",
        errors: [{ messageId: 'caughtErrorShape' }],
      },
    ],
  },
);
ruleTester.run('preserve wrapped error causes', withoutFixes(ruleModule(preserveErrorCause)), {
  valid: [
    'try { load(); } catch (error) { throw normalizeFailure(error); }',
    "export const failure = new Error('failed');",
    "try { load(); } catch (error) { throw new Error('failed', { cause: error }); }",
    {
      code: "try { load(); } catch (error) { throw new DomainFailure('invalid-input'); }",
      options: [
        {
          wrappers: [
            {
              name: 'DomainFailure',
              optionsIndex: 2,
              classificationIndex: 0,
              unclassifiedValue: 'unknown',
            },
          ],
        },
      ],
    },
    {
      code: "try { load(); } catch (error) { throw new DomainFailure('unknown', undefined, { cause: error }); }",
      options: [
        {
          wrappers: [
            {
              name: 'DomainFailure',
              optionsIndex: 2,
              classificationIndex: 0,
              unclassifiedValue: 'unknown',
            },
          ],
        },
      ],
    },
  ],
  invalid: [
    {
      code: "try { load(); } catch (error) { throw new Error('bounded external failure'); }",
      errors: [{ messageId: 'lostCause' }],
    },
    {
      code: 'try { load(); } catch (error) { throw new Error(error.message); }',
      errors: [{ messageId: 'lostCause' }],
    },
    {
      code: "try { load(); } catch (error) { throw new DomainFailure('unknown'); }",
      options: [
        {
          wrappers: [
            {
              name: 'DomainFailure',
              optionsIndex: 2,
              classificationIndex: 0,
              unclassifiedValue: 'unknown',
            },
          ],
        },
      ],
      errors: [{ messageId: 'lostCause' }],
    },
  ],
});
