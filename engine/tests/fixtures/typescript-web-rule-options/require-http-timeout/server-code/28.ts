import fs from "fs";
export const like = () => fetch("/api/like", { method: "POST" });
