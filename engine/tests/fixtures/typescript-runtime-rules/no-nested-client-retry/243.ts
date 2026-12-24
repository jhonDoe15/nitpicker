import pRetry from "p-retry"; import * as sdk from "openai"; import OpenAI from "openai"; const client = new sdk.OpenAI(); await pRetry(() => client.chat.completions.create({ model, messages }));
