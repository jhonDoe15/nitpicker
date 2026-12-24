import { AzureOpenAI } from "openai"; import pRetry from "p-retry"; let client; client ??= new AzureOpenAI({}); await pRetry(() => client.images.generate({ prompt }));
