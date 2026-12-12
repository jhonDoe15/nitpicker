import Ajv from "ajv";
export function make() { return new Ajv().errors; }