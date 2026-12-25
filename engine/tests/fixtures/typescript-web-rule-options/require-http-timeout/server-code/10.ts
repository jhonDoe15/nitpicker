import { spawn } from "child_process";
export const start = async (url) => {
  await fetch(url);
  spawn("sync");
};
