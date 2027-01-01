import { configuredRuleTester, typescriptRuleTester } from '../../../test-support/rule-tester.mts';

const OPERATIONS = [
  ['client-dynamodb', 'DynamoDBClient', 'BatchWriteItemCommand', 'UnprocessedItems'],
  ['lib-dynamodb', 'DynamoDBDocumentClient', 'BatchWriteCommand', 'UnprocessedItems'],
  ['client-s3', 'S3Client', 'DeleteObjectsCommand', 'Errors'],
  ['client-sqs', 'SQSClient', 'SendMessageBatchCommand', 'Failed'],
  ['client-sqs', 'SQSClient', 'DeleteMessageBatchCommand', 'Failed'],
  ['client-sqs', 'SQSClient', 'ChangeMessageVisibilityBatchCommand', 'Failed'],
  ['client-kinesis', 'KinesisClient', 'PutRecordsCommand', 'FailedRecordCount` or `Records'],
  [
    'client-firehose',
    'FirehoseClient',
    'PutRecordBatchCommand',
    'FailedPutCount` or `RequestResponses',
  ],
] as const;

for (const [module, client, command, fields] of OPERATIONS) {
  const build =
    client === 'DynamoDBDocumentClient'
      ? `import { DynamoDBClient } from '@aws-sdk/client-dynamodb';
         const client = ${client}.from(new DynamoDBClient({}));`
      : `const client = new ${client}({});`;
  const prefix = `import { ${client}, ${command} } from '@aws-sdk/${module}'; ${build}`;
  const send = `client.send(new ${command}(input))`;
  typescriptRuleTester().run(`no-ignored-cloud-batch-failure: ${command}`, {
    valid: [
      `${prefix} const response = await ${send}; handle(response);`,
      `${prefix} async function run() { return ${send}; }`,
      `${prefix} const response = await ${send}; handle(response['${fields.split('`')[0] ?? ''}']);`,
      `${prefix} await ${send}.then(handle);`,
      `${prefix} client.send(new ${command}(input), (error, response) => handle(response));`,
      `${prefix} client.send(new ${command}(input), options, callback);`,
      `import { ${client}, ${command} } from './own-client'; const client = new ${client}(); await ${send};`,
      `import { ${command} } from '@aws-sdk/${module}'; const client = unrelated(); await ${send};`,
      `${prefix} function run(client) { return ${send}; }`,
    ],
    invalid: [
      {
        code: `${prefix} await ${send};`,
        errors: [{ messageId: 'partial', data: { command, fields } }],
      },
      {
        code: `${prefix} try { await ${send}; } catch (error) { report(error); }`,
        errors: [{ messageId: 'partial', data: { command, fields } }],
      },
      {
        code: `${prefix} const response = await ${send}; report(response.$metadata.httpStatusCode);`,
        errors: [{ messageId: 'partial', data: { command, fields } }],
      },
    ],
  });
}

const JAVASCRIPT = `import { S3Client, DeleteObjectsCommand } from '@aws-sdk/client-s3';
const client = new S3Client({});`;

configuredRuleTester({ languageOptions: { ecmaVersion: 'latest', sourceType: 'module' } }).run(
  'no-ignored-cloud-batch-failure: JavaScript',
  {
    valid: [
      `${JAVASCRIPT} const response = await client.send(new DeleteObjectsCommand(input)); report(response.Errors);`,
    ],
    invalid: [
      {
        code: `${JAVASCRIPT} await client.send(new DeleteObjectsCommand(input));`,
        errors: [
          { messageId: 'partial', data: { command: 'DeleteObjectsCommand', fields: 'Errors' } },
        ],
      },
    ],
  },
);
