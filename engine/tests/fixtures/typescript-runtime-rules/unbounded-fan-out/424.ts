await Promise.all(this.configService.get("hosts").map((item) => fetch(item)));
