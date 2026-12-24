import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; const client = new OpenAI({ apiKey }); await pRetry(() => create({ model, messages }));
