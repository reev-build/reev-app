import { zodToInputSchema } from "../src/core.js";
import { z } from "zod";
import Ajv from "ajv";

const shape = {
  path: z.string(),
  title: z.string().optional(),
  blocks: z.array(
    z
      .object({
        type: z.enum(["heading", "paragraph"]),
        text: z.string().optional(),
        rows: z.array(z.array(z.union([z.string(), z.number()]))).optional(),
      })
      .passthrough(),
  ),
};
const schema = zodToInputSchema(shape);
console.log("schema:", JSON.stringify(schema).slice(0, 260));
const ajv = new Ajv({ allowUnionTypes: true });
const validate = ajv.compile(schema);
const ok = validate({ path: "a.docx", title: "ت", blocks: [{ type: "heading", text: "x" }] });
console.log("ajv pass?", ok, validate.errors?.slice(0, 2));
