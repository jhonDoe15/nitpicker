const text = process.env.HOSTS;
const hosts = text.split(",").map((host) => host.trim());
await Promise.all(hosts.map((item) => fetch(item)));
