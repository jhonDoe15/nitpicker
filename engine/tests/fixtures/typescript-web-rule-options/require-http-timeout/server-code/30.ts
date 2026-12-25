import fs from "fs";
const LIKES = "/api/likes/";
export const like = (id) => fetch(LIKES + id + "/add");
