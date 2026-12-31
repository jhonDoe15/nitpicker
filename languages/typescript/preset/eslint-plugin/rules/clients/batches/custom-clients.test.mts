import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const PREFIX = `import { S3Client, DeleteObjectsCommand } from '@aws-sdk/client-s3';
const client = new S3Client({});`;
const SEND = 'await client.send(new DeleteObjectsCommand(input));';
const MIDDLEWARE = `next => async args => {
  const result = await next(args);
  if (result.output.Errors?.length) throw new Error('partial');
  return result;
}`;
const WRAPPER = `async command => {
  const response = await raw(command);
  if (response.Errors?.length) throw new Error('partial');
  return response;
}`;

typescriptRuleTester().run('no-ignored-cloud-batch-failure: customized SDK behavior', {
  valid: [
    `${PREFIX} S3Client.prototype.send = safeSend; ${SEND}`,
    `${PREFIX} configureClientClass(S3Client); ${SEND}`,
    `${PREFIX} configureCommandClass(DeleteObjectsCommand); ${SEND}`,
    `import * as AWS from '@aws-sdk/client-s3';
     AWS.S3Client.prototype.send = safeSend;
     const client = new AWS.S3Client({}); await client.send(new AWS.DeleteObjectsCommand(input));`,

    `${PREFIX} import { waitUntilObjectNotExists } from '@aws-sdk/client-s3';
     async function run() { await client.send(new DeleteObjectsCommand(input)).finally(async () => {
       for (const key of keys) await waitUntilObjectNotExists({ client }, { Bucket: input.Bucket, Key: key });
     }); }`,
    `${PREFIX} client.middlewareStack.add(${MIDDLEWARE}); ${SEND}`,
    `${PREFIX} client.middlewareStack.addRelativeTo(${MIDDLEWARE}, options); ${SEND}`,
    `${PREFIX} client.middlewareStack.use(plugin); ${SEND}`,
    `${PREFIX} const alias = client; alias.middlewareStack.add(${MIDDLEWARE}); ${SEND}`,
    `${PREFIX} const raw = client.send.bind(client); client.send = ${WRAPPER}; ${SEND}`,
    `${PREFIX} const alias = client; const raw = alias.send.bind(alias); alias.send = ${WRAPPER}; ${SEND}`,
    `${PREFIX} configureClient(client); ${SEND}`,
    `${PREFIX} const command = new DeleteObjectsCommand(input);
     command.middlewareStack.add(${MIDDLEWARE}); await client.send(command);`,
    `${PREFIX} const command = new DeleteObjectsCommand(input); const alias = command;
     alias.middlewareStack.add(${MIDDLEWARE}); await client.send(command);`,
    `import type { S3Client } from '@aws-sdk/client-s3';
     import { DeleteObjectsCommand } from '@aws-sdk/client-s3';
     async function run(client: S3Client) { client = safeWrapper; ${SEND} }`,
    `${PREFIX} import { waitUntilObjectNotExists } from '@aws-sdk/client-s3';
     async function run() { ${SEND} for (const key of keys) {
       await waitUntilObjectNotExists({ client }, { Bucket: input.Bucket, Key: key });
     } }`,
    `import { DynamoDBClient } from '@aws-sdk/client-dynamodb';
     import { DynamoDBDocumentClient, BatchWriteCommand } from '@aws-sdk/lib-dynamodb';
     const base = new DynamoDBClient({}); base.middlewareStack.add(plugin);
     const client = DynamoDBDocumentClient.from(base); await client.send(new BatchWriteCommand(input));`,
  ],
  invalid: [],
});
