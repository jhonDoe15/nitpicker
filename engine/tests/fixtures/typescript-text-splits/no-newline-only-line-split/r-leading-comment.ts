#!/usr/bin/env node
/* \r */
import { readFileSync } from "node:fs";
export const lines = readFileSync("a", "utf8").split("\n");
