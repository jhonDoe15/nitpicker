import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const PREFIX = `import { S3Client, DeleteObjectsCommand } from '@aws-sdk/client-s3';
const client = new S3Client({ maxAttempts: 9 });`;
const SEND = 'client.send(new DeleteObjectsCommand(input))';
const errors = [
  { messageId: 'partial', data: { command: 'DeleteObjectsCommand', fields: 'Errors' } },
];
const wrap = (body: string) => `${PREFIX} async function run(input) { ${body} }`;

typescriptRuleTester().run('no-ignored-cloud-batch-failure: response flow', {
  valid: [
    wrap(`await ${SEND}.finally(cleanup);`),
    wrap(`const response = await ${SEND}; const alias = response; log(alias.Deleted);`),
    wrap(`const { Deleted } = await ${SEND}; return Deleted;`),
    wrap(`const response = (await ${SEND}) as Output; return response.Deleted;`),
    wrap(
      `const response = await ${SEND};
       if (response.Deleted.length !== input.Delete.Objects.length) throw new Error('partial');`,
    ),
    wrap(`const { Errors } = await ${SEND}; if (Errors.length) throw new Error('partial');`),
    wrap(`await ${SEND}.catch(report).then(handle);`),
    wrap(`const promise = ${SEND}.finally(cleanup); return promise;`),

    wrap(`return await ${SEND};`),
    wrap(`const response = await ${SEND}; return response;`),
    wrap(`const response = await ${SEND}; inspect(response);`),
    wrap(
      `const response = await ${SEND}; if (response.Errors?.length) throw new Error('partial');`,
    ),
    wrap(`const response = await ${SEND}; response.Errors?.forEach(report);`),
    wrap(`const response = await ${SEND}; const alias = response; inspect(alias.Errors);`),
    wrap(`const response = await ${SEND}; const { Errors: failed } = response; report(failed);`),
    wrap(`const response = await ${SEND}; const { Errors = [] } = response; report(Errors);`),
    wrap(`const response = await ${SEND}; report(response[field]);`),
    wrap(`const { Errors, ...rest } = await ${SEND}; report(rest);`),
    wrap(`let response; response = await ${SEND}; return response;`),
    wrap(`const response = await ${SEND}; response = other; report(response.Errors);`),
    wrap(`return (await ${SEND}).Errors;`),
    wrap(`await ${SEND}.then(({ Errors }) => report(Errors));`),
    wrap(`const promise = ${SEND}; return promise;`),
    wrap(`const promise = ${SEND}; await promise.then(({ Errors }) => report(Errors));`),
    wrap(`await wrapper(() => ${SEND});`),
    `${PREFIX} export const response = await ${SEND};`,
    `${PREFIX} const response = await ${SEND}; export { response };`,
    `${PREFIX} import { PutObjectCommand } from '@aws-sdk/client-s3'; await client.send(new PutObjectCommand(input));`,
    `import { TransactWriteCommand, DynamoDBDocumentClient } from '@aws-sdk/lib-dynamodb';
     const client = DynamoDBDocumentClient.from(base); await client.send(new TransactWriteCommand(input));`,
    `${PREFIX} import { DeleteObjectsCommand as Own } from './commands'; await client.send(new Own(input));`,
    `${PREFIX} function run(DeleteObjectsCommand) { client.send(new DeleteObjectsCommand(input)); }`,
    `${PREFIX} async function run(client) { await client.send(new DeleteObjectsCommand(input)); }`,
    `${PREFIX} const command = getCommand(); await client.send(command);`,
    `${PREFIX} await client.send(...args);`,
    `${PREFIX} client.send(new DeleteObjectsCommand(input), callback);`,
  ],
  invalid: [
    wrap(`await ${SEND}.catch(report);`),

    wrap(`const promise = ${SEND}; await promise.catch(report);`),

    wrap(`const response = await ${SEND};`),
    wrap(`void ${SEND};`),
    wrap(`${SEND};`),
    wrap(`const { Errors } = await ${SEND};`),
    wrap(`return (await ${SEND}).$metadata;`),
    wrap(`try { await ${SEND}; } catch { retry(); }`),
    `${PREFIX} const command = new DeleteObjectsCommand(input); await client.send(command);`,
    `import { S3Client as Store, DeleteObjectsCommand as Delete } from '@aws-sdk/client-s3';
     const store = new Store({}); const alias = store; await alias.send(new Delete(input));`,
    `import * as AWS from '@aws-sdk/client-s3';
     const store = new AWS.S3Client({}); await store.send(new AWS.DeleteObjectsCommand(input));`,
    `import type { S3Client } from '@aws-sdk/client-s3';
     import { DeleteObjectsCommand } from '@aws-sdk/client-s3';
     async function run(client: S3Client) { await client.send(new DeleteObjectsCommand(input)); }`,
    `import { DynamoDBClient } from '@aws-sdk/client-dynamodb';
     import { DynamoDBDocumentClient, BatchWriteCommand } from '@aws-sdk/lib-dynamodb';
     const client = DynamoDBDocumentClient.from(new DynamoDBClient({}));
     await client.send(new BatchWriteCommand(input));`,
  ].map((code) => ({
    code,
    errors: code.includes('BatchWriteCommand')
      ? [
          {
            messageId: 'partial',
            data: { command: 'BatchWriteCommand', fields: 'UnprocessedItems' },
          },
        ]
      : errors,
  })),
});
