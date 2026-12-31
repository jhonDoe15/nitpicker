import { expect, it } from 'vitest';
import { engineAnswers } from '../../../test-support/engine-cases/answers/engine-answers.mts';
import { engineCases } from '../../../test-support/engine-cases/answers/engine-case.mts';

it('leaves a deep catch chain unknown without overflowing the engine stack', () => {
  const chain = '.catch(report)'.repeat(2000);
  const code = `import { S3Client, DeleteObjectsCommand } from '@aws-sdk/client-s3';
    const client = new S3Client({});
    await client.send(new DeleteObjectsCommand(input))${chain};`;
  const cases = engineCases(
    { languageOptions: { ecmaVersion: 'latest', sourceType: 'module' } },
    { valid: [code], invalid: [] },
  );
  const answers = engineAnswers({ names: ['no-ignored-cloud-batch-failure'], policy: {} }, cases);

  expect(answers.map(({ findings }) => findings)).toEqual([[]]);
});
