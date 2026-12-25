import fs from "fs";
export const like = (id) => fetch(`/api/like?id=${id}`);
