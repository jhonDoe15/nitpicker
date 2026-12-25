await Promise.all(config.getConfig("a").getStringArray("b").map((item) => fetch(item)));
