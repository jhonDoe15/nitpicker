await Promise.all(Object.values(config.hosts ?? { main: "https://a.test" }).map((item) => fetch(item)));
