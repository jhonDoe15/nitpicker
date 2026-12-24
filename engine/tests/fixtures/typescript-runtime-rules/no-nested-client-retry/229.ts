import OpenAI from "openai"; const client = new OpenAI(); await lib.pRetry(() => client.chat.completions.create({ model, messages }));
