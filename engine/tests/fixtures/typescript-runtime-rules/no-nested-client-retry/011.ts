import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); import { pRetry } from "./retry"; await pRetry(() => client.chat.completions.create({ model, messages }), { retries: 3 });
