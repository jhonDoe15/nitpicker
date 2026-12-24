import pRetry from "p-retry"; import OpenAI from "openai"; for (const client of clients) { await pRetry(() => client.chat.completions.create({ model, messages })); }
