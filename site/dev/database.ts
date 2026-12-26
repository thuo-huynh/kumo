/** The board's real SQL in a Postgres that lives in this process, answering as Supabase's API does. For `npm run site` and the tests. */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { PGlite } from "@electric-sql/pglite";

const MIGRATIONS = join(import.meta.dirname, "../supabase/migrations");

export interface Answer {
  status: number;
  body: unknown;
}

export async function openDatabase() {
  const db = new PGlite();
  await db.exec("create role anon; create role authenticated;");
  for (const file of readdirSync(MIGRATIONS).sort()) await db.exec(readFileSync(join(MIGRATIONS, file), "utf8"));

  /** What a POST to /rest/v1/rpc/`name` gives a visitor at `address`. */
  async function rpc(name: string, args: Record<string, unknown>, address = "127.0.0.1"): Promise<Answer> {
    const names = Object.keys(args);
    if (![name, ...names].every((x) => /^\w+$/.test(x))) return { status: 400, body: { message: "Bad name" } };
    try {
      return await db.transaction(async (tx) => {
        const known = await tx.query<{ set: boolean }>("select proretset as set from pg_proc where proname = $1 and pronamespace = 'public'::regnamespace", [name]);
        if (!known.rows.length) return { status: 404, body: { message: "No such function" } };
        await tx.query("select set_config('request.headers', $1, true)", [JSON.stringify({ "x-forwarded-for": address })]);
        await tx.exec("set local role anon");
        const call = `public.${name}(${names.map((key, i) => `${key} => $${i + 1}`).join(", ")})`;
        const { rows } = await tx.query<Record<string, unknown>>(`select * from ${call}`, Object.values(args));
        return { status: 200, body: known.rows[0].set ? rows : Object.values(rows[0])[0] };
      });
    } catch (error) {
      const { code = "", message } = error as { code?: string; message: string };
      return { status: code.startsWith("PT") ? Number(code.slice(2)) : 400, body: { code, message } };
    }
  }

  return { db, rpc };
}
