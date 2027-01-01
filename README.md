# c41

Edit photos like film, in the browser. Load a roll of JPEGs from a phone or a small camera, edit them, develop the whole roll at once, take the finished photos to the phone, the computer or Telegram. Free, made for no profit.

State: people sign in through Telegram (the Mini App of [@c41app](https://t.me/c41app)), load photos into rolls and choose which ones stay. The editor and developing come next.

| Part | Where |
|---|---|
| Server: accounts, API, the bot | `server/`, Rust (axum, sqlx), Postgres |
| Page | `web/`, Svelte 5 |
| Deploy | `docker-compose.yml`: the app, its own Postgres and hourly dumps; variables in `.env.example`. Photos and dumps lie in `DATA_DIR`: copy that folder to another machine |

```sh
./server/test.sh                       # all the server's tests, with a Postgres of their own (docker)
cd web && pnpm install && pnpm check && pnpm build
```

Sign-up is closed unless `SIGNUP=open`; `SIGNUP_ALLOW` lists who may make an account while it is closed.

## Licence

The code is free software under the [GNU Affero General Public License, version 3](LICENSE): take it, change it, run it; whoever runs a changed c41 as a site opens the changes too. Film tables, when they come, keep the licences of their authors in folders of their own.
