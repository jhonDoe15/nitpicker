import OpenAI from "openai"; import pRetry from "p-retry"; const get = () => new OpenAI({ apiKey: nextKey() }); await pRetry(() => get().responses.create({ model }));
