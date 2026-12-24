import * as aws from "@aws-sdk/client-lambda"; import pRetry from "p-retry"; await pRetry(() => aws.send(new ConverseCommand({ modelId })));
