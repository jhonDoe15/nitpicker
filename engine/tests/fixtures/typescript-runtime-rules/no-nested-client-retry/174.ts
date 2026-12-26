import pRetry from "p-retry"; class OpenAI {} const client = new OpenAI(); await pRetry(() => client.chat.completions.create({ model, messages }));
