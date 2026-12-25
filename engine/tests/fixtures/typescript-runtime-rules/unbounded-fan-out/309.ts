const sources = config.getOptionalStringArray("sources") ?? [];
await Promise.all(sources.map((item) => fetch(item)));
