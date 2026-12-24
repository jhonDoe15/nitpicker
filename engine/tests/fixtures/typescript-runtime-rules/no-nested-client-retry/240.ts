import pRetry from "p-retry"; import { SNS, PublishCommand } from "@aws-sdk/client-sns"; const client = new SNS({}); await pRetry(() => client.send(new PublishCommand({ Message })));
