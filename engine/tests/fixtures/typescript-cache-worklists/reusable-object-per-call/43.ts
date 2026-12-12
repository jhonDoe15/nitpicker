import Ajv from "ajv";
export function valid(schema: object, data: unknown) { return new Ajv().compile(schema)(data); }