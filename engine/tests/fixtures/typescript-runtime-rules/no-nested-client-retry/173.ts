import pRetry from "p-retry"; import { Other } from "openai"; const client = new Other(); await pRetry(() => client.chat.completions.create({ model, messages }));
