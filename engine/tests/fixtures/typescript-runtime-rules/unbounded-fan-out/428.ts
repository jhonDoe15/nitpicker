const { hosts } = this.config;
await Promise.all(hosts.map((item) => fetch(item)));
