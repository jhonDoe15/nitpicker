import { describe, expect, it } from 'vitest';
import { requestValidationFindings } from './request-validation.mts';
import { answering, requestFor } from './test-support/engine-answer.mts';

const REQUEST = requestFor(['src/order.dto.ts']);
const ROW = {
  rule: 'skipped-request-validation',
  file: 'src/order.dto.ts',
  line: 2,
  message: 'never run',
};

describe('requestValidationFindings', () => {
  it('reports each rule the engine names', () => {
    const found = requestValidationFindings(REQUEST, answering({ findings: [ROW] }));
    expect(found).toEqual([
      {
        tool: 'structure',
        rule: 'skipped-request-validation',
        classification: 'descriptive',
        identity: 'skipped-request-validation:de5f9d00b87299970956237d',
        path: 'src/order.dto.ts',
        location: { line: 2 },
        message:
          'never run If this is intended, add {"rule":"skipped-request-validation","paths":["src/order.dto.ts"],' +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
    ]);
  });

  it('keeps an excepted file quiet', () => {
    const exceptions = [
      {
        paths: ['src/order.dto.ts'],
        rule: 'skipped-request-validation',
        reason: 'checked by the gateway',
      },
    ];
    const found = requestValidationFindings(
      { ...REQUEST, exceptions },
      answering({ findings: [ROW] }),
    );
    expect(found).toEqual([]);
  });

  it('reports nothing when the engine fails', () => {
    const failed = { run: () => ({ status: 1, stdout: '', stderr: 'boom' }) };
    expect(requestValidationFindings(REQUEST, failed)).toEqual([]);
  });
});
