import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); import { backOff } from "exponential-backoff"; await backOff(() => client.chat.completions.create({ model, messages }));
