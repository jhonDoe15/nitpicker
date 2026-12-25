import fs from "fs";
export const load = (url) => fetch(url, { keepalive: !(url.length > 5) });
