import OpenAI from "openai"; import pRetry, { AbortError } from "p-retry"; const client = new OpenAI({ apiKey }); await pRetry(async () => client.embeddings.create({ input: await fetchText(url) }));
