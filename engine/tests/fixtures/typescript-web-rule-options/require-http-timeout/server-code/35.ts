import fs from "fs";
export const load = (host) => fetch(host + "/orders");
