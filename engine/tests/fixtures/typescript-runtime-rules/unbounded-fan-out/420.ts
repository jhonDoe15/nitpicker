await Promise.all(Object.values(config.hosts).map((item) => fetch(item)));
