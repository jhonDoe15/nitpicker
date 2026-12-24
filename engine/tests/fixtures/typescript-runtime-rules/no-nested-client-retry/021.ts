import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); import pRetry, { AbortError } from "p-retry"; await pRetry(() => client.files.retrieve(id));
