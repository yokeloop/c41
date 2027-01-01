# c41

Edit photos like film, in the browser. Load a roll of JPEGs from a phone or a small camera, edit them, develop the whole roll at once, take the finished photos to the phone, the computer or Telegram. Free, made for no profit.

State: the base. People sign in through Telegram (the Mini App of [@c41app](https://t.me/c41app)); loading, the editor and developing come next.

| Part | Where |
|---|---|
| Server: accounts, API, the bot | `server/`, Rust (axum, sqlx), Postgres |
| Page | `web/`, Svelte 5 |
| Deploy | `docker-compose.yml`: the app and its own Postgres; variables in `.env.example` |

```sh
./server/test.sh                       # all the server's tests, with a Postgres of their own (docker)
cd web && pnpm install && pnpm check && pnpm build
```

Sign-up is closed unless `SIGNUP=open`; `SIGNUP_ALLOW` lists who may make an account while it is closed.
