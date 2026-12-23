import { cleanup, effect, signal, type Accessor } from "nsh";
import { type ApiError, request } from "../../../api/client";
import type { PostsRequest, PostView } from "../../../api/types";
import { createNewest } from "../../../state/answers";

/** How many posts one request brings. */
const PAGE = 100;

export interface PostFeed {
  posts: Accessor<PostView[]>;
  total: Accessor<number>;
  /** Whether the posts asked for have arrived. */
  ready: Accessor<boolean>;
  error: Accessor<ApiError | null>;
  more: () => void;
}

/** Reads the posts `query` asks for, page by page, and again when it changes. */
export function createPostFeed(query: () => { filter: Omit<PostsRequest, "offset" | "limit">; version: string } | null): PostFeed {
  const posts = signal<PostView[]>([]);
  const total = signal(0);
  const ready = signal(false);
  const error = signal<ApiError | null>(null);
  const newest = createNewest();
  let filter: Omit<PostsRequest, "offset" | "limit"> | null = null;
  let loading = false;
  let shown = "";

  const read = (offset: number, limit: number): void => {
    if (!filter) return;
    const asked = { ...filter, offset, limit };
    const done = (failure: ApiError | null) => {
      error.set(failure);
      loading = false;
      ready.set(true);
    };
    loading = true;
    void newest(
      () => request("simulations/posts", asked),
      (page) => {
        posts.set(offset === 0 ? page.posts : [...posts(), ...page.posts]);
        total.set(page.total);
        done(null);
      },
      done,
    );
  };

  effect(() => {
    const next = query();
    filter = next?.filter ?? null;
    const name = JSON.stringify(filter);
    const sameList = name === shown;
    shown = name;
    // An effect may not write signals itself.
    const start = setTimeout(() => {
      if (!sameList) {
        ready.set(false);
        posts.set([]);
      }
      read(0, sameList ? Math.max(PAGE, posts().length) : PAGE);
    }, 0);
    cleanup(() => clearTimeout(start));
  });

  return {
    posts,
    total,
    ready,
    error,
    more: () => {
      if (!loading && posts().length < total()) read(posts().length, PAGE);
    },
  };
}
