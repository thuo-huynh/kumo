import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import BackIcon from "../../../src/assets/icons/chevron-left.svg?react";
import UpIcon from "../../../src/assets/icons/chevron-up.svg?react";
import CommentIcon from "./comment.svg?react";
import SearchIcon from "../../../src/assets/icons/search.svg?react";
import { ago, FILTERS, KINDS, pickIdeas, similarIdeas, STATUSES, type Board, type Comment, type Draft, type Filter, type Idea, type Kind, type Sort } from "./board";

const EMPTY: Draft = { title: "", body: "", kind: "feature", author: "" };
const NAME = "kumo-name";
const message = (error: unknown) => (error instanceof Error ? error.message : String(error));
const openInUrl = () => Number(new URLSearchParams(location.search).get("y")) || null;

export function BoardPage({ board }: { board: Board }) {
  const [ideas, setIdeas] = useState<Idea[] | null>(null);
  const [failed, setFailed] = useState("");
  const [notice, setNotice] = useState("");
  const [open, setOpen] = useState(openInUrl);
  const [draft, setDraft] = useState<Draft>(() => ({ ...EMPTY, author: localStorage.getItem(NAME) ?? "" }));
  const [view, setView] = useState<View>({ filter: "active", sort: "votes", search: "" });
  const voting = useRef(new Set<number>());

  const load = useCallback(async () => {
    setFailed("");
    try {
      setIdeas(await board.ideas());
    } catch (error) {
      setFailed(message(error));
    }
  }, [board]);
  useEffect(() => void load(), [load]);

  useEffect(() => {
    const back = () => {
      setNotice("");
      setOpen(openInUrl());
    };
    addEventListener("popstate", back);
    return () => removeEventListener("popstate", back);
  }, []);
  const go = (id: number | null) => {
    history.pushState(null, "", id ? `?y=${id}` : location.pathname);
    setNotice("");
    setOpen(id);
    scrollTo(0, 0);
  };

  const change = (id: number, next: (idea: Idea) => Partial<Idea>) =>
    setIdeas((all) => all && all.map((idea) => (idea.id === id ? { ...idea, ...next(idea) } : idea)));

  async function vote({ id, voted }: Idea) {
    if (voting.current.has(id)) return;
    voting.current.add(id);
    setNotice("");
    const turn = (on: boolean) => change(id, ({ votes }) => ({ voted: on, votes: votes + (on ? 1 : -1) }));
    turn(!voted);
    try {
      const votes = await board.vote(id, !voted);
      change(id, () => ({ votes, voted: !voted }));
    } catch (error) {
      turn(voted);
      setNotice(message(error));
    } finally {
      voting.current.delete(id);
    }
  }

  async function add() {
    const id = await board.add(draft);
    localStorage.setItem(NAME, draft.author);
    setDraft({ ...EMPTY, author: draft.author });
    // Shown at once, even if the list cannot be read again just now.
    const made: Idea = { ...draft, id, status: "open", reply: null, created_at: new Date().toISOString(), votes: 1, voted: true, comments: 0 };
    setIdeas((all) => [...(all ?? []), made]);
    go(id);
    void load();
    setNotice("Đã đăng góp ý. Cảm ơn bạn!");
  }

  const shown = open && ideas?.find((idea) => idea.id === open);
  return (
    <main className="board">
      <p role="status" className="notice" hidden={!notice}>
        {notice}
      </p>
      {failed && !ideas ? (
        <div className="blank">
          <h1>Chưa tải được góp ý</h1>
          <p>{failed}</p>
          <button className="button" onClick={load}>
            Thử lại
          </button>
        </div>
      ) : open ? (
        <div className="detail">
          <button className="back" onClick={() => go(null)}>
            <BackIcon aria-hidden /> Tất cả góp ý
          </button>
          {shown ? (
            <Detail key={shown.id} idea={shown} board={board} onVote={vote} onComment={() => change(shown.id, (x) => ({ comments: x.comments + 1 }))} />
          ) : ideas ? (
            <h1>Góp ý này không còn nữa</h1>
          ) : (
            <Loading />
          )}
        </div>
      ) : (
        <>
          <header>
            <h1>
              Góp ý <span>cho Kumo</span>
            </h1>
            <p>Bỏ phiếu cho điều bạn muốn có, hoặc viết điều chưa ai nói. Không cần tài khoản.</p>
          </header>
          <div className="columns">
            <IdeaForm draft={draft} onChange={setDraft} similar={similarIdeas(ideas ?? [], draft.title)} onOpen={go} onSend={add} />
            <List ideas={ideas} view={view} onView={setView} onOpen={go} onVote={vote} />
          </div>
        </>
      )}
    </main>
  );
}

function Loading() {
  return (
    <div role="status" aria-label="Đang tải" className="loading">
      <i />
      <i />
      <i />
    </div>
  );
}

function VoteButton({ idea, onVote }: { idea: Idea; onVote: (idea: Idea) => void }) {
  return (
    <button className="vote" aria-pressed={idea.voted} aria-label={`Bỏ phiếu cho “${idea.title}”, ${idea.votes} phiếu`} onClick={() => onVote(idea)}>
      <UpIcon aria-hidden />
      {idea.votes}
    </button>
  );
}

function Facts({ idea }: { idea: Idea }) {
  return (
    <p className="facts">
      <b data-status={idea.status}>{STATUSES[idea.status]}</b>
      <span>{KINDS[idea.kind]}</span>
      <span>
        {idea.author || "Ẩn danh"}, <time dateTime={idea.created_at}>{ago(idea.created_at)}</time>
      </span>
      {idea.comments > 0 && (
        <span aria-label={`${idea.comments} bình luận`}>
          <CommentIcon aria-hidden /> {idea.comments}
        </span>
      )}
    </p>
  );
}

const link = (id: number, onOpen: (id: number) => void) => ({
  href: `?y=${id}`,
  onClick: (event: React.MouseEvent) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey) return;
    event.preventDefault();
    onOpen(id);
  },
});

interface View {
  filter: Filter;
  sort: Sort;
  search: string;
}

interface ListProps {
  ideas: Idea[] | null;
  view: View;
  onView: (view: View) => void;
  onOpen: (id: number) => void;
  onVote: (idea: Idea) => void;
}

function List({ ideas, view, onView, onOpen, onVote }: ListProps) {
  const { filter, sort, search } = view;
  // The order holds while voting, so a row does not jump away from the pointer.
  const count = ideas?.length;
  const order = useMemo(() => pickIdeas(ideas ?? [], filter, sort, search).map((idea) => idea.id), [count, filter, sort, search]);
  const rows = order.flatMap((id) => ideas?.find((idea) => idea.id === id) ?? []);

  return (
    <section aria-label="Danh sách góp ý" className="list">
      <div className="tools">
        <div className="filters" role="group" aria-label="Trạng thái">
          {(Object.keys(FILTERS) as Filter[]).map((id) => (
            <button key={id} aria-pressed={filter === id} onClick={() => onView({ ...view, filter: id })}>
              {FILTERS[id].label}
            </button>
          ))}
        </div>
        <label className="search">
          <SearchIcon aria-hidden />
          <input type="search" placeholder="Tìm góp ý" aria-label="Tìm góp ý" value={search} onChange={(e) => onView({ ...view, search: e.target.value })} />
        </label>
        <select aria-label="Sắp xếp" value={sort} onChange={(e) => onView({ ...view, sort: e.target.value as Sort })}>
          <option value="votes">Nhiều phiếu</option>
          <option value="new">Mới nhất</option>
        </select>
      </div>
      {!ideas ? (
        <Loading />
      ) : rows.length ? (
        <ul>
          {rows.map((idea) => (
            <li key={idea.id}>
              <VoteButton idea={idea} onVote={onVote} />
              <div>
                <h2>
                  <a {...link(idea.id, onOpen)}>{idea.title}</a>
                </h2>
                {idea.body && <p className="excerpt">{idea.body}</p>}
                <Facts idea={idea} />
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <p className="none">{search ? `Không có góp ý nào khớp “${search}”.` : filter === "active" ? "Chưa có góp ý nào. Bạn mở hàng nhé?" : "Chưa có góp ý nào ở mục này."}</p>
      )}
    </section>
  );
}

/** Sends once at a time; says what went wrong and keeps what was typed. */
function useSend(send: () => Promise<void>) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await send();
    } catch (e) {
      setError(message(e));
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, submit };
}

interface FormProps {
  draft: Draft;
  onChange: (draft: Draft) => void;
  similar: Idea[];
  onOpen: (id: number) => void;
  onSend: () => Promise<void>;
}

function IdeaForm({ draft, onChange, similar, onOpen, onSend }: FormProps) {
  const { busy, error, submit } = useSend(onSend);
  const set = (more: Partial<Draft>) => onChange({ ...draft, ...more });
  return (
    <form onSubmit={submit} aria-label="Viết góp ý">
      <label>
        Bạn muốn Kumo làm gì?
        <input required minLength={4} maxLength={120} value={draft.title} onChange={(e) => set({ title: e.target.value })} placeholder="Ví dụ: hẹn giờ tắt nhạc" />
      </label>
      {similar.length > 0 && (
        <div className="similar">
          <p>Có thể đã có người nói rồi. Bỏ phiếu cho góp ý đó sẽ nhanh hơn:</p>
          <ul>
            {similar.map((idea) => (
              <li key={idea.id}>
                <a {...link(idea.id, onOpen)}>{idea.title}</a> {idea.votes} phiếu
              </li>
            ))}
          </ul>
        </div>
      )}
      <label>
        Kể thêm <small>không bắt buộc</small>
        <textarea rows={5} maxLength={4000} value={draft.body} onChange={(e) => set({ body: e.target.value })} placeholder="Lúc nào bạn cần nó? Bây giờ bạn đang làm tạm thế nào?" />
      </label>
      <fieldset>
        <legend>Loại góp ý</legend>
        {(Object.keys(KINDS) as Kind[]).map((kind) => (
          <label key={kind}>
            <input type="radio" name="kind" checked={draft.kind === kind} onChange={() => set({ kind })} />
            {KINDS[kind]}
          </label>
        ))}
      </fieldset>
      <label>
        Tên hiển thị <small>không bắt buộc</small>
        <input maxLength={40} autoComplete="nickname" value={draft.author} onChange={(e) => set({ author: e.target.value })} placeholder="Ẩn danh" />
      </label>
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      <button className="button" disabled={busy}>
        {busy ? "Đang gửi…" : "Đăng góp ý"}
      </button>
      <p className="fine">
        Góp ý hiện công khai, nên đừng ghi thông tin riêng. Địa chỉ IP chỉ được giữ ở dạng băm, để chặn spam. Lỗi bảo mật thì{" "}
        <a href="https://github.com/thuo-huynh/kumo/security/policy">báo riêng ở đây</a>.
      </p>
    </form>
  );
}

function Detail({ idea, board, onVote, onComment }: { idea: Idea; board: Board; onVote: (idea: Idea) => void; onComment: () => void }) {
  const [comments, setComments] = useState<Comment[] | null>(null);
  const [failed, setFailed] = useState("");
  const [body, setBody] = useState("");
  const [author, setAuthor] = useState(() => localStorage.getItem(NAME) ?? "");
  const load = useCallback(async () => {
    setFailed("");
    try {
      setComments(await board.comments(idea.id));
    } catch (error) {
      setFailed(message(error));
    }
  }, [board, idea.id]);
  useEffect(() => void load(), [load]);

  const { busy, error, submit } = useSend(async () => {
    await board.comment(idea.id, body, author);
    localStorage.setItem(NAME, author);
    setBody("");
    onComment();
    await load();
  });

  return (
    <article>
      <VoteButton idea={idea} onVote={onVote} />
      <div>
        <h1>{idea.title}</h1>
        <Facts idea={idea} />
        {idea.body && <p className="said">{idea.body}</p>}
        {idea.reply && (
          <section className="reply">
            <h2>Kumo trả lời</h2>
            <p className="said">{idea.reply}</p>
          </section>
        )}
        <section aria-label="Bình luận" className="comments">
          <h2>Bình luận</h2>
          {failed ? (
            <p role="alert" className="error">
              {failed}{" "}
              <button type="button" onClick={load}>
                Thử lại
              </button>
            </p>
          ) : !comments ? (
            <Loading />
          ) : comments.length ? (
            <ul>
              {comments.map((c) => (
                <li key={c.id}>
                  <p className="facts">
                    <strong>{c.author || "Ẩn danh"}</strong>
                    <time dateTime={c.created_at}>{ago(c.created_at)}</time>
                  </p>
                  <p className="said">{c.body}</p>
                </li>
              ))}
            </ul>
          ) : (
            <p className="none">Chưa có bình luận nào.</p>
          )}
          <form onSubmit={submit} aria-label="Viết bình luận">
            <label>
              Bình luận của bạn
              <textarea required rows={3} maxLength={2000} value={body} onChange={(e) => setBody(e.target.value)} />
            </label>
            <label>
              Tên hiển thị <small>không bắt buộc</small>
              <input maxLength={40} autoComplete="nickname" value={author} onChange={(e) => setAuthor(e.target.value)} placeholder="Ẩn danh" />
            </label>
            {error && (
              <p role="alert" className="error">
                {error}
              </p>
            )}
            <button className="button" disabled={busy}>
              {busy ? "Đang gửi…" : "Gửi bình luận"}
            </button>
          </form>
        </section>
      </div>
    </article>
  );
}
