import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); await client.chat.completions.create({ model, messages });
