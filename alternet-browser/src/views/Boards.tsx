import { useMemo, useState } from "react";
import { useBrowser, useUi } from "../context";
import { Field, IconButton, Problem, Skeleton } from "../components/controls";
import { Icon } from "../components/Icon";
import { Seal } from "../components/Seal";
import { api, type PostView } from "../lib/api";
import { NAME, shortKey } from "../lib/address";
import { formatAgo, formatDateTime } from "../lib/format";
import { useLoad, useRefreshOnShow } from "../lib/useLoad";

/** `arg` is empty, a board name, or `board/post id`. */
export function Boards({ arg }: { arg: string }) {
  const { t, toast, fail } = useUi();
  const { visit } = useBrowser();
  const followed = useLoad(api.followedBoards);
  useRefreshOnShow(followed);
  const [name, setName] = useState("");
  const [board = "", topic = ""] = arg.split("/");
  const problem = name && !NAME.test(name) ? t.boards.invalidName : null;

  const go = (next: string) => visit({ kind: "view", view: "boards", arg: next });

  const follow = async (target: string) => {
    try {
      await api.followBoard(target);
      await followed.reload();
      go(target);
    } catch (error) {
      fail(error);
    }
  };

  const unfollow = async () => {
    try {
      await api.unfollowBoard(board);
      toast(t.boards.unfollowed(board), { label: t.common.undo, run: () => void follow(board) });
      await followed.reload();
      go("");
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className="view wide">
      <h1>{t.views.boards}</h1>
      <p className="intro">{t.boards.intro}</p>
      <div className="boards">
        <div className="board-side">
          {followed.error && <Problem error={followed.error} onRetry={followed.reload} />}
          {followed.data && followed.data.length > 0 && (
            <ul className="board-list">
              {followed.data.map((b) => (
                <li key={b}>
                  <button type="button" aria-current={b === board || undefined} onClick={() => go(b)}>
                    {b}
                  </button>
                </li>
              ))}
            </ul>
          )}
          <form
            className="stack"
            onSubmit={(event) => {
              event.preventDefault();
              if (!name || problem) return;
              setName("");
              void follow(name);
            }}
          >
            <Field
              label={t.boards.followLabel}
              placeholder={t.boards.followPlaceholder}
              value={name}
              spellCheck={false}
              autoComplete="off"
              problem={problem}
              onChange={(event) => setName(event.target.value.toLowerCase())}
            />
            <button type="submit" className="button" disabled={!name || problem !== null}>
              {t.boards.follow}
            </button>
          </form>
        </div>
        {board ? (
          <BoardPosts key={board} board={board} topic={topic} go={go} onUnfollow={unfollow} />
        ) : (
          followed.data && (
            <p className="empty">{followed.data.length > 0 ? t.boards.choose : t.boards.none}</p>
          )
        )}
      </div>
    </div>
  );
}

interface Topic {
  first: PostView;
  replies: PostView[];
}

/** Groups posts by the first post they descend from, most recently active topic first. */
function groupTopics(posts: PostView[]): Topic[] {
  const byId = new Map(posts.map((p) => [p.id, p]));
  const rootOf = (post: PostView) => {
    let root = post;
    const seen = new Set([root.id]);
    for (;;) {
      const parent = root.parent === null ? undefined : byId.get(root.parent);
      if (!parent || seen.has(parent.id)) return root;
      seen.add(parent.id);
      root = parent;
    }
  };
  const topics = new Map<string, Topic>();
  for (const post of posts) {
    const root = rootOf(post);
    const topic = topics.get(root.id) ?? { first: root, replies: [] };
    if (post !== root) topic.replies.push(post);
    topics.set(root.id, topic);
  }
  return [...topics.values()].sort((a, b) => lastPost(b) - lastPost(a));
}

function lastPost({ first, replies }: Topic): number {
  return Math.max(first.createdAt, ...replies.map((r) => r.createdAt));
}

function BoardPosts({
  board,
  topic,
  go,
  onUnfollow,
}: {
  board: string;
  topic: string;
  go: (arg: string) => void;
  onUnfollow: () => void;
}) {
  const { t, lang, toast, fail } = useUi();
  const posts = useLoad(() => api.loadBoard(board), board);
  const topics = useMemo(() => groupTopics(posts.data ?? []), [posts.data]);
  const [writing, setWriting] = useState(false);
  const shown = topics.find((x) => x.first.id === topic);

  const send = async (parent: string | null, title: string, body: string) => {
    try {
      const { received } = await api.postToBoard(board, parent, title, body);
      toast(received > 0 ? t.boards.received(received) : t.boards.receivedNone);
      setWriting(false);
      await posts.reload();
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };

  const hide = async (post: PostView, hidden: boolean) => {
    try {
      await api.hideAuthor(post.author, hidden);
      if (hidden) {
        toast(t.boards.hidden(post.authorName ?? shortKey(post.author)), {
          label: t.common.undo,
          run: () => void hide(post, false),
        });
      }
      await posts.reload();
    } catch (error) {
      fail(error);
    }
  };

  if (posts.error) return <Problem error={posts.error} onRetry={posts.reload} />;
  if (!posts.data) return <Skeleton rows={4} />;

  if (shown) {
    return (
      <div className="board-main">
        <button type="button" className="text-button" onClick={() => go(board)}>
          <Icon name="back" size={15} />
          {t.boards.back(board)}
        </button>
        <h2 className="topic-title">{shown.first.title || t.boards.reply}</h2>
        <Post post={shown.first} onHide={hide} />
        {shown.replies.length > 0 && (
          <div className="replies">
            {shown.replies.map((reply) => (
              <Post key={reply.id} post={reply} onHide={hide} />
            ))}
          </div>
        )}
        <Composer key={shown.first.id} reply onSend={(_, body) => send(shown.first.id, "", body)} />
      </div>
    );
  }

  return (
    <div className="board-main">
      <div className="section-head">
        <h2>{board}</h2>
        <div className="row">
          <IconButton icon="reload" label={t.boards.refresh} onClick={() => void posts.reload()} />
          <button type="button" className="button quiet" onClick={onUnfollow}>
            {t.boards.unfollow}
          </button>
          <button type="button" className="button primary" aria-expanded={writing} onClick={() => setWriting(!writing)}>
            {t.boards.newThread}
          </button>
        </div>
      </div>
      {writing && <Composer onSend={(title, body) => send(null, title, body)} onCancel={() => setWriting(false)} />}
      {topics.length === 0 ? (
        <p className="empty">{t.boards.noThreads}</p>
      ) : (
        <ul className="topics">
          {topics.map((x) => (
            <li key={x.first.id}>
              <button type="button" onClick={() => go(`${board}/${x.first.id}`)}>
                <Seal address={x.first.author} size={32} />
                <span className="topic-text">
                  <strong>{x.first.title || x.first.body.slice(0, 80)}</strong>
                  <span className="topic-excerpt">{x.first.body}</span>
                  <span className="meta">
                    <Author post={x.first} />
                    <span>{t.boards.replies(x.replies.length)}</span>
                    <span>{t.boards.lastPost(formatAgo(lastPost(x), lang))}</span>
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function Author({ post }: { post: PostView }) {
  const { t } = useUi();
  const name = post.own ? t.common.you : post.authorName;
  return name ? <strong title={post.author}>{name}</strong> : <code title={post.author}>{shortKey(post.author)}</code>;
}

function Post({ post, onHide }: { post: PostView; onHide: (post: PostView, hidden: boolean) => void }) {
  const { t, lang } = useUi();
  const { openSite } = useBrowser();
  return (
    <article className="post">
      <Seal address={post.author} size={28} />
      <div>
        <header className="meta">
          <Author post={post} />
          <time dateTime={new Date(post.createdAt * 1000).toISOString()} title={formatDateTime(post.createdAt, lang)}>
            {formatAgo(post.createdAt, lang)}
          </time>
          <span className="post-actions">
            <IconButton icon="user" size={16} label={t.boards.openAuthor} onClick={() => openSite(post.author)} />
            {!post.own && (
              <IconButton icon="hide" size={16} label={t.boards.hide} onClick={() => onHide(post, true)} />
            )}
          </span>
        </header>
        <p className="post-body">
          <LinkedText text={post.body} />
        </p>
      </div>
    </article>
  );
}

const SITE_LINK = /(alter:\/\/[a-z2-7]{56}(?:\/[^\s<>"]*)?)/;

/** Text of others is shown as text; only full `alter://` addresses become links. */
function LinkedText({ text }: { text: string }) {
  const { openSite } = useBrowser();
  return text.split(SITE_LINK).map((part, i) =>
    i % 2 === 0 ? (
      part
    ) : (
      <button key={i} type="button" className="inline-link" title={part} onClick={() => openSite(part)}>
        {part.slice(0, 16)}…{part.slice(58)}
      </button>
    ),
  );
}

const MAX_TITLE = 100;
const MAX_BODY = 4000;

function Composer({
  reply,
  onSend,
  onCancel,
}: {
  reply?: boolean;
  onSend: (title: string, body: string) => Promise<boolean>;
  onCancel?: () => void;
}) {
  const { t } = useUi();
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    setBusy(true);
    if (await onSend(title.trim(), body.trim())) setBody("");
    setBusy(false);
  };

  return (
    <form className="composer stack" onSubmit={submit}>
      {!reply && (
        <Field
          label={t.boards.title}
          value={title}
          maxLength={MAX_TITLE}
          autoFocus
          onChange={(event) => setTitle(event.target.value)}
        />
      )}
      <label className="field">
        {reply ? t.boards.reply : t.boards.body}
        <textarea
          rows={reply ? 3 : 5}
          value={body}
          maxLength={MAX_BODY}
          placeholder={reply ? t.boards.replyPlaceholder : undefined}
          onChange={(event) => setBody(event.target.value)}
        />
      </label>
      <div className="row end">
        {onCancel && (
          <button type="button" className="button quiet" onClick={onCancel}>
            {t.common.cancel}
          </button>
        )}
        <button type="submit" className="button primary" disabled={busy || !body.trim() || (!reply && !title.trim())}>
          {busy ? t.boards.posting : reply ? t.boards.reply : t.boards.post}
        </button>
      </div>
    </form>
  );
}
