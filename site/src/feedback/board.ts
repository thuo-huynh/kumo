/** The feedback board's data: what the database's functions take and give, and how the page picks from it. */
export type Kind = "feature" | "improve" | "bug";
export type Status = "open" | "planned" | "doing" | "done" | "declined";

export interface Idea {
  id: number;
  title: string;
  body: string;
  kind: Kind;
  author: string;
  status: Status;
  reply: string | null;
  created_at: string;
  votes: number;
  voted: boolean;
  comments: number;
}

export interface Comment {
  id: number;
  body: string;
  author: string;
  created_at: string;
}

export interface Draft {
  title: string;
  body: string;
  kind: Kind;
  author: string;
}

export const KINDS: Record<Kind, string> = { feature: "Tính năng mới", improve: "Cải thiện", bug: "Báo lỗi" };
export const STATUSES: Record<Status, string> = {
  open: "Đang xem",
  planned: "Sẽ làm",
  doing: "Đang làm",
  done: "Đã có",
  declined: "Chưa làm",
};

export const FILTERS = {
  active: { label: "Đang mở", has: ["open", "planned", "doing"] },
  planned: { label: "Sẽ làm", has: ["planned"] },
  doing: { label: "Đang làm", has: ["doing"] },
  done: { label: "Đã có", has: ["done"] },
  all: { label: "Tất cả", has: Object.keys(STATUSES) },
} satisfies Record<string, { label: string; has: string[] }>;
export type Filter = keyof typeof FILTERS;
export type Sort = "votes" | "new";

/** Without case or Vietnamese marks, so "hen gio" finds "Hẹn giờ". */
export const fold = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replace(/đ/gi, "d")
    .toLowerCase()
    .trim();

export function pickIdeas(ideas: Idea[], filter: Filter, sort: Sort, search: string): Idea[] {
  const words = fold(search).split(/\s+/);
  const has: string[] = FILTERS[filter].has;
  return ideas
    .filter((idea) => {
      const text = fold(`${idea.title} ${idea.body}`);
      return has.includes(idea.status) && words.every((word) => text.includes(word));
    })
    .sort((a, b) => (sort === "votes" ? b.votes - a.votes : 0) || b.created_at.localeCompare(a.created_at));
}

/** Up to three ideas that may already say what is being typed: at least two words, and half of them, in common. */
export function similarIdeas(ideas: Idea[], title: string): Idea[] {
  const words = [...new Set(fold(title).split(/[^\p{L}\p{N}]+/u))].filter((word) => word.length > 1);
  return ideas
    .map((idea) => {
      const theirs = new Set(fold(idea.title).split(/[^\p{L}\p{N}]+/u));
      return { idea, common: words.filter((word) => theirs.has(word)).length };
    })
    .filter(({ common }) => common >= 2 && common * 2 >= words.length)
    .sort((a, b) => b.common - a.common || b.idea.votes - a.idea.votes)
    .slice(0, 3)
    .map(({ idea }) => idea);
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [["year", 31536e3], ["month", 2592e3], ["day", 86400], ["hour", 3600], ["minute", 60]];
const relative = new Intl.RelativeTimeFormat("vi", { numeric: "auto" });

export function ago(at: string, now = Date.now()): string {
  const seconds = (now - Date.parse(at)) / 1000;
  const unit = UNITS.find(([, size]) => seconds >= size);
  return unit ? relative.format(-Math.floor(seconds / unit[1]), unit[0]).toLowerCase() : "vừa xong";
}

export class BoardError extends Error {
  constructor(readonly status: number) {
    super(
      status === 429
        ? "Bạn gửi hơi nhanh. Chờ một lúc rồi thử lại nhé."
        : status === 404
          ? "Góp ý này không còn nữa."
          : status === 400
            ? "Nội dung quá ngắn hoặc quá dài. Sửa lại rồi gửi nhé."
            : "Không kết nối được. Kiểm tra mạng rồi thử lại.",
    );
  }
}

/** A random id for this browser, so it votes once for each idea. */
export function voterId(): string {
  const KEY = "kumo-voter";
  let id = localStorage.getItem(KEY);
  if (!id) localStorage.setItem(KEY, (id = crypto.randomUUID()));
  return id;
}

export interface Board {
  ideas(): Promise<Idea[]>;
  comments(idea: number): Promise<Comment[]>;
  /** Gives the new idea's id. */
  add(draft: Draft): Promise<number>;
  /** Gives how many votes there are now. */
  vote(idea: number, on: boolean): Promise<number>;
  comment(idea: number, body: string, author: string): Promise<number>;
}

export function connectBoard(url: string, key: string, voter: string): Board {
  async function call<T>(name: string, args: object): Promise<T> {
    const answer = await fetch(`${url}/rest/v1/rpc/${name}`, {
      method: "POST",
      headers: { "content-type": "application/json", ...(key && { apikey: key }) },
      body: JSON.stringify(args),
    }).catch(() => null);
    if (!answer?.ok) throw new BoardError(answer?.status ?? 0);
    return answer.json();
  }
  return {
    ideas: () => call("kumo_list_ideas", { p_voter: voter }),
    comments: (idea) => call("kumo_list_comments", { p_idea: idea }),
    add: ({ title, body, kind, author }) => call("kumo_add_idea", { p_voter: voter, p_title: title, p_body: body, p_kind: kind, p_author: author }),
    vote: (idea, on) => call("kumo_set_vote", { p_voter: voter, p_idea: idea, p_on: on }),
    comment: (idea, body, author) => call("kumo_add_comment", { p_idea: idea, p_body: body, p_author: author }),
  };
}
