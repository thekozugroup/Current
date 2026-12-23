import { cleanup, effect, signal, type Accessor } from "nsh";
import { type ApiError, normalizeError, request } from "../../../api/client";
import type { PostsRequest, PostView } from "../../../api/types";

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
  let current = 0;
  let filter: Omit<PostsRequest, "offset" | "limit"> | null = null;
  let loading = false;
  let shown = "";

  const read = async (offset: number, limit: number): Promise<void> => {
    if (!filter) return;
    const number = ++current;
    loading = true;
    try {
      const page = await request("simulations/posts", { ...filter, offset, limit });
      if (number !== current) return;
      posts.set(offset === 0 ? page.posts : [...posts(), ...page.posts]);
      total.set(page.total);
      error.set(null);
    } catch (reason) {
      if (number === current) error.set(normalizeError(reason));
    } finally {
      if (number === current) {
        loading = false;
        ready.set(true);
      }
    }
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
      void read(0, sameList ? Math.max(PAGE, posts().length) : PAGE);
    }, 0);
    cleanup(() => clearTimeout(start));
  });
  cleanup(() => current++);

  return {
    posts,
    total,
    ready,
    error,
    more: () => {
      if (!loading && posts().length < total()) void read(posts().length, PAGE);
    },
  };
}
