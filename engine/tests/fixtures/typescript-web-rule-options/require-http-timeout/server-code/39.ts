import fs from "fs";
export const like = () => fetch(new Request("/api/like", { method: "POST" }));
