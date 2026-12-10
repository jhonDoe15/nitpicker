import { expect, it } from 'vitest';
import { useScripts } from '../../test-support/python-rule-scripts.mts';

const { single, describeRules } = useScripts({
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
});

const STDLIB = 'import logging\n\nlogger = logging.getLogger(__name__)\n\n';
const LOGURU = 'from loguru import logger\n\n';
const STRUCTLOG = 'import structlog\n\nlog = structlog.get_logger()\n\n';

function rethrown(code: string) {
  return single(code).filter(
    (line) =>
      line.startsWith('log-and-rethrow ') || line.startsWith('catch-log-without-exception '),
  );
}

function handler(prelude: string, body: string, name = 'error') {
  const lines = body.split('\n').map((line) => `    ${line}`);
  return `${prelude}try:\n    run()\nexcept ValueError as ${name}:\n${lines.join('\n')}\n`;
}

describeRules('log-and-rethrow', () => {
  it.each([
    ['exception then a bare raise', STDLIB, 'logger.exception("failed")\nraise'],
    ['exception then raise of the error', STDLIB, 'logger.exception("failed")\nraise error'],
    [
      'exception then a wrapping raise',
      STDLIB,
      'logger.exception("failed")\nraise RuntimeError("x") from error',
    ],
    ['error with exc_info=True', STDLIB, 'logger.error("failed", exc_info=True)\nraise'],
    ['warning with exc_info of the error', STDLIB, 'logger.warning("x", exc_info=error)\nraise'],
    ['an f-string with the error', STDLIB, 'logger.error(f"failed: {error}")\nraise'],
    ['the error as an argument', STDLIB, 'logger.error("failed: %s", error)\nraise'],
    ['a member of the error', STDLIB, 'logger.error("failed: %s", error.args)\nraise'],
    ['a critical log', STDLIB, 'logger.critical("failed: %s", error)\nraise'],
    ['the logging function', 'import logging\n\n', 'logging.error("failed: %s", error)\nraise'],
    ['a logger on self', STDLIB, 'self.logger.error(f"{error}")\nraise'],
    ['loguru', LOGURU, 'logger.exception("failed")\nraise'],
    ['structlog', STRUCTLOG, 'log.error("failed", exc_info=True)\nraise'],
    ['a statement between', STDLIB, 'logger.error(f"{error}")\ncleanup()\nraise'],
    ['a raise that wraps the error', STDLIB, 'logger.error("x: %s", error)\nraise Failed("x", error)'],
  ])('flags %s', (_name, prelude, body) => {
    const [finding, ...rest] = rethrown(handler(prelude, body));

    expect(finding).toMatch(/^log-and-rethrow src\/mod\.py:\d+ \S+\(\.\.\.\)$/u);
    expect(rest).toEqual([]);
  });

  it.each([
    ['a debug log', STDLIB, 'logger.debug(f"failed: {error}")\nraise'],
    ['an info log', STDLIB, 'logger.info("failed", exc_info=True)\nraise'],
    ['a log without the error', STDLIB, 'logger.error("failed")\nraise'],
    ['a log and a return', STDLIB, 'logger.exception("failed")\nreturn None'],
    ['a raise without the cause', STDLIB, 'logger.exception("failed")\nraise RuntimeError("x")'],
    ['a raise before the log', STDLIB, 'raise\nlogger.exception("failed")'],
    ['a conditional raise', STDLIB, 'logger.exception("failed")\nif strict:\n    raise'],
    ['a conditional log', STDLIB, 'if verbose:\n    logger.exception("failed")\nraise'],
    ['an early return', STDLIB, 'logger.exception("failed")\nreturn 1\nraise'],
    ['an object that is not a logger', STDLIB, 'reporter.error(str(error))\nraise'],
    ['print', STDLIB, 'print(error)\nraise'],
  ])('allows %s', (_name, prelude, body) => {
    expect(rethrown(handler(prelude, body))).toEqual([]);
  });

  it('flags an unnamed handler that logs the exception and re-raises', () => {
    const code = `${STDLIB}try:\n    run()\nexcept ValueError:\n    logger.exception("failed")\n    raise\n`;

    expect(rethrown(code)).toEqual(['log-and-rethrow src/mod.py:8 logger.exception(...)']);
  });

  it('names the logger call in the finding', () => {
    expect(rethrown(handler(STDLIB, 'logger.exception("failed")\nraise'))).toEqual([
      'log-and-rethrow src/mod.py:8 logger.exception(...)',
    ]);
  });

  it('does not report a log that is already reported without the exception', () => {
    const code = handler(STDLIB, 'logger.error(f"{error}")\nraise RuntimeError("x")');

    expect(rethrown(code)).toEqual(['catch-log-without-exception src/mod.py:8 logger.error(...)']);
  });
});
