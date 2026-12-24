import { AbortError } from "p-retry"; import OpenAI from "openai"; const client = new OpenAI(); await AbortError(() => client.chat.completions.create({ model, messages }));
