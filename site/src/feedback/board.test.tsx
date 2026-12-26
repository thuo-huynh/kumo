import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ago, BoardError, pickIdeas, similarIdeas, type Board, type Comment, type Idea } from "./board";
import { BoardPage } from "./BoardPage";

const idea = (id: number, title: string, more: Partial<Idea> = {}): Idea => ({
  id, title, body: "", kind: "feature", author: "", status: "open", reply: null, votes: id, voted: false, comments: 0,
  created_at: `2026-12-0${id}T00:00:00Z`, ...more,
});
const IDEAS = [
  idea(1, "Hẹn giờ tắt nhạc", { reply: "Sẽ có.", status: "planned" }),
  idea(2, "Thư mục cho playlist"),
  idea(3, "Nghe thử bài hát", { status: "done" }),
];

describe("choosing ideas", () => {
  const ids = (list: Idea[]) => list.map((x) => x.id);
  it("filters by status, then sorts", () => {
    expect(ids(pickIdeas(IDEAS, "active", "votes", ""))).toEqual([2, 1]);
    expect(ids(pickIdeas(IDEAS, "done", "votes", ""))).toEqual([3]);
    expect(ids(pickIdeas([idea(1, "a", { votes: 9 }), idea(2, "b")], "all", "new", ""))).toEqual([2, 1]);
  });
  it("finds words typed without Vietnamese marks", () => {
    expect(ids(pickIdeas([...IDEAS, idea(4, "Đổi màu")], "all", "votes", "hen GIO"))).toEqual([1]);
    expect(ids(pickIdeas([idea(4, "Đổi màu")], "all", "votes", "doi"))).toEqual([4]);
  });
  it("suggests only ideas with enough in common", () => {
    expect(ids(similarIdeas(IDEAS, "hẹn giờ để tắt"))).toEqual([1]);
    expect(similarIdeas(IDEAS, "nhạc")).toEqual([]);
    expect(similarIdeas(IDEAS, "")).toEqual([]);
  });
  it("tells the time since", () => {
    const now = Date.parse("2026-12-10T00:00:00Z");
    expect(ago("2026-12-09T23:59:50Z", now)).toBe("vừa xong");
    expect(ago("2026-12-07T00:00:00Z", now)).toBe("3 ngày trước");
  });
});

describe("the feedback page", () => {
  let ideas: Idea[];
  let comments: Comment[];
  let board: { [K in keyof Board]: ReturnType<typeof vi.fn<Board[K]>> };
  beforeEach(() => {
    history.replaceState(null, "", "/gop-y");
    localStorage.clear();
    window.scrollTo = () => {};
    ideas = IDEAS;
    comments = [];
    board = {
      ideas: vi.fn(async () => ideas),
      comments: vi.fn(async () => comments),
      add: vi.fn(async (draft) => {
        ideas = [...ideas, idea(9, draft.title, { voted: true, votes: 1 })];
        return 9;
      }),
      vote: vi.fn(async (_id, on) => (on ? 40 : 39)),
      comment: vi.fn(async (_id, body, author) => comments.push({ id: 1, body, author, created_at: new Date().toISOString() })),
    };
    render(<BoardPage board={board} />);
  });
  afterEach(cleanup);
  const type = (label: RegExp, value: string) => fireEvent.change(screen.getByRole("textbox", { name: label }), { target: { value } });

  it("votes, shows the count the board gives, and takes the vote back", async () => {
    const button = await screen.findByRole("button", { name: /Bỏ phiếu cho “Thư mục/ });
    fireEvent.click(button);
    expect(button).toHaveAttribute("aria-pressed", "true");
    await vi.waitFor(() => expect(button).toHaveTextContent("40"));
    fireEvent.click(button);
    await vi.waitFor(() => expect(button).toHaveTextContent("39"));
    expect(board.vote.mock.calls).toEqual([[2, true], [2, false]]);
  });

  it("puts the vote back when it could not be sent, and says why", async () => {
    board.vote.mockRejectedValue(new BoardError(429));
    const button = await screen.findByRole("button", { name: /Bỏ phiếu cho “Thư mục/ });
    fireEvent.click(button);
    expect(await screen.findByText(/hơi nhanh/)).toBeVisible();
    expect(button).toHaveAttribute("aria-pressed", "false");
    expect(button).toHaveTextContent("2");
  });

  it("points to a similar idea while a title is typed", async () => {
    await screen.findByRole("link", { name: "Hẹn giờ tắt nhạc" });
    type(/Bạn muốn Kumo/, "tắt nhạc theo giờ");
    const form = within(screen.getByRole("form", { name: "Viết góp ý" }));
    fireEvent.click(form.getByRole("link", { name: "Hẹn giờ tắt nhạc" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Hẹn giờ tắt nhạc" })).toBeInTheDocument();
    expect(screen.getByText("Sẽ có.")).toBeInTheDocument();
    expect(location.search).toBe("?y=1");
  });

  it("sends an idea and opens it", async () => {
    type(/Bạn muốn Kumo/, "Bản cho Linux");
    type(/Tên hiển thị/, "An");
    fireEvent.click(screen.getByRole("radio", { name: "Cải thiện" }));
    fireEvent.click(screen.getByRole("button", { name: "Đăng góp ý" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Bản cho Linux" })).toBeInTheDocument();
    expect(board.add).toHaveBeenCalledWith({ title: "Bản cho Linux", body: "", kind: "improve", author: "An" });
  });

  it("opens a sent idea even when the list cannot be read again", async () => {
    await screen.findByRole("link", { name: "Hẹn giờ tắt nhạc" });
    board.ideas.mockRejectedValue(new BoardError(0));
    type(/Bạn muốn Kumo/, "Bản cho Linux");
    fireEvent.click(screen.getByRole("button", { name: "Đăng góp ý" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Bản cho Linux" })).toBeInTheDocument();
    expect(screen.getByText(/Đã đăng góp ý/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Tất cả góp ý" }));
    expect(screen.queryByText(/Đã đăng góp ý/)).not.toBeInTheDocument();
  });

  it("keeps what was typed when sending fails", async () => {
    board.add.mockRejectedValue(new BoardError(0));
    type(/Bạn muốn Kumo/, "Bản cho Linux");
    fireEvent.click(screen.getByRole("button", { name: "Đăng góp ý" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/Không kết nối được/);
    expect(screen.getByRole("textbox", { name: /Bạn muốn Kumo/ })).toHaveValue("Bản cho Linux");
  });

  it("adds a comment", async () => {
    fireEvent.click(await screen.findByRole("link", { name: "Thư mục cho playlist" }));
    type(/Bình luận của bạn/, "Mình cũng cần");
    fireEvent.click(screen.getByRole("button", { name: "Gửi bình luận" }));
    expect(await screen.findByText("Mình cũng cần")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: /Bình luận của bạn/ })).toHaveValue("");
  });

  it("offers another try when the list does not load", async () => {
    cleanup();
    board.ideas.mockRejectedValueOnce(new BoardError(500));
    render(<BoardPage board={board} />);
    fireEvent.click(await screen.findByRole("button", { name: "Thử lại" }));
    expect(await screen.findByRole("link", { name: "Hẹn giờ tắt nhạc" })).toBeInTheDocument();
  });
});
