import { Socket } from "node:net"; class Link extends Socket {} export function open(port: number) { const link = new Link(); link.connect(port); }
