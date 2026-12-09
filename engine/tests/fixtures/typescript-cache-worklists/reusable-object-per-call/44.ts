import Ajv from "ajv";
export function valid(schema: object, data: unknown) { const ajv = new Ajv(); const check = ajv.compile(schema); return check(data); }