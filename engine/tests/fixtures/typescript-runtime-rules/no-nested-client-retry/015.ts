import { client } from "./client"; import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; await pRetry(() => client.chat.completions.create({ model, messages }), { retries: 3 });
