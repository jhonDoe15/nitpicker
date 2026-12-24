import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); import retry from "async-retry"; await retry(() => client.chat.completions.create({ model, messages }));
