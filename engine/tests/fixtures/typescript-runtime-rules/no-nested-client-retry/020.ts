import OpenAI from "./openai"; const client = new OpenAI(); import pRetry, { AbortError } from "p-retry"; await pRetry(() => client.chat.completions.create({ model, messages }), { retries: 3 });
