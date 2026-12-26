await Promise.all(config.getConfig("a")[name]("b").map((item) => fetch(item)));
