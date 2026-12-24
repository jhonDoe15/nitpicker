import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; const [client] = [new OpenAI()]; await pRetry(() => client.chat.completions.create({ model, messages }), { retries: 3 });
