import { beforeAll, beforeEach, describe, expect, it } from "vitest";
import { openDatabase } from "./database";

const ME = "00000000-0000-4000-8000-000000000001";
const YOU = "00000000-0000-4000-8000-000000000002";
let base: Awaited<ReturnType<typeof openDatabase>>;
beforeAll(async () => {
  base = await openDatabase();
});
beforeEach(() => base.db.exec("truncate kumo_feedback.ideas, kumo_feedback.votes, kumo_feedback.comments, kumo_feedback.writes"));

const add = (more = {}, address?: string) =>
  base.rpc("kumo_add_idea", { p_voter: ME, p_title: "Hẹn giờ tắt nhạc", p_body: "", p_kind: "feature", p_author: "", ...more }, address);
const list = async (voter = ME) => (await base.rpc("kumo_list_ideas", { p_voter: voter })).body as Record<string, unknown>[];

describe("the feedback board's database", () => {
  it("keeps an idea with its author's vote", async () => {
    const { body: id } = await add({ p_title: "  Hẹn giờ \n tắt nhạc ", p_author: " An " });
    expect(await list()).toMatchObject([{ id, title: "Hẹn giờ tắt nhạc", author: "An", status: "open", votes: 1, voted: true, comments: 0 }]);
    expect(await list(YOU)).toMatchObject([{ votes: 1, voted: false }]);
  });

  it("counts one vote for each browser, and takes it back", async () => {
    const { body: id } = await add();
    const vote = (p_on: boolean) => base.rpc("kumo_set_vote", { p_voter: YOU, p_idea: id, p_on });
    expect((await vote(true)).body).toBe(2);
    expect((await vote(true)).body).toBe(2);
    expect((await vote(false)).body).toBe(1);
  });

  it("keeps comments in the order they came", async () => {
    const { body: id } = await add();
    for (const p_body of ["một", "hai"]) await base.rpc("kumo_add_comment", { p_idea: id, p_body, p_author: "" });
    expect((await base.rpc("kumo_list_comments", { p_idea: id })).body).toMatchObject([{ body: "một" }, { body: "hai" }]);
    expect(await list()).toMatchObject([{ comments: 2 }]);
  });

  it("refuses what is too short, too long or of no known kind", async () => {
    expect((await add({ p_title: "   a   " })).status).toBe(400);
    expect((await add({ p_body: "a".repeat(4001) })).status).toBe(400);
    expect((await add({ p_kind: "spam" })).status).toBe(400);
    expect(await list()).toEqual([]);
  });

  it("slows down one address without stopping the others", async () => {
    for (let i = 0; i < 5; i++) expect((await add({}, "1.1.1.1")).status).toBe(200);
    expect((await add({}, "1.1.1.1")).status).toBe(429);
    expect((await add({}, "2.2.2.2")).status).toBe(200);
    expect(JSON.stringify((await base.db.query("select * from kumo_feedback.writes")).rows)).not.toContain("1.1.1.1");
  });

  it("takes the IPv6 addresses of one home as one", async () => {
    for (let i = 0; i < 5; i++) await add({}, `2001:db8:1:2::${i}`);
    expect((await add({}, "2001:db8:1:2:ffff::9")).status).toBe(429);
    expect((await add({}, "2001:db8:1:3::1")).status).toBe(200);
  });

  it("refuses a comment with nothing in it", async () => {
    const { body: id } = await add();
    expect((await base.rpc("kumo_add_comment", { p_idea: id, p_body: " \n\n ", p_author: "" })).status).toBe(400);
  });

  it("shows nothing of a hidden idea and takes nothing for it", async () => {
    const { body: id } = await add();
    await base.rpc("kumo_add_comment", { p_idea: id, p_body: "một", p_author: "" });
    await base.db.exec("update kumo_feedback.ideas set hidden = true");
    expect(await list()).toEqual([]);
    expect((await base.rpc("kumo_list_comments", { p_idea: id })).body).toEqual([]);
    expect((await base.rpc("kumo_set_vote", { p_voter: YOU, p_idea: id, p_on: true })).status).toBe(404);
    expect((await base.rpc("kumo_add_comment", { p_idea: id, p_body: "hai", p_author: "" })).status).toBe(404);
  });

  it("gives visitors no way to the tables", async () => {
    for (const table of ["ideas", "votes", "comments", "writes", "salt"])
      await expect(
        base.db.transaction(async (tx) => {
          await tx.exec("set local role anon");
          await tx.query(`select * from kumo_feedback.${table}`);
        }),
      ).rejects.toThrow(/permission denied/);
  });
});
