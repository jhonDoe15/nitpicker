import pRetry from "p-retry"; const client = shared.client; await pRetry(() => client.chat.completions.create({ model, messages }));
