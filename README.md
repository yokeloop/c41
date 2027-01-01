# c41

Edit photos like film, in the browser. Load a roll of JPEGs from a phone or a small camera, or the DNG of a phone that shoots RAW, edit them, develop the whole roll at once, take the finished photos to the phone, the computer or Telegram. Free, made for no profit.

Open [@c41app](https://t.me/c41app) in Telegram or the page in a browser, load photos into a roll, leave out what you do not need, edit the rest with sliders, films and presets, give what suits the light to the whole roll, and press **Develop**: the server makes finished JPEGs, full size, and the roll has a version 1. Edit on and develop again: only what has changed is made anew, version 1 stays. Take the photos one by one, as an archive or into the chat with the bot. Photos sent to the bot as files (up to 20 MB each) go into a new roll.

| Part | Where |
|---|---|
| Server: accounts, rolls, developing, the bot | `server/`, Rust (axum, sqlx, rayon), Postgres |
| Page with the editor | `web/`, Svelte 5, WebGL2 |
| The installed app | `web/sw.js`, `web/public/app.webmanifest`: the page, the films and copies of photos kept on the device, editing without a connection, Share from the gallery |
| The engine, twice | `web/src/ed/gl` draws the edit under the finger, `server/src/engine.rs` makes the finished photo; on the same copy they differ by about one level of 255, which is JPEG's own noise |
| RAW | `server/src/raw.rs`: LibRaw (`dcraw_emu`) opens a DNG, noise goes, light and colour are fitted to the preview the phone put into it; the finished photo is made from 16 bits. A JPEG and a DNG of one shot are one photo, in whatever order they come |
| Films | `web/public/films`, 103 tables, a licence in each folder |
| The bot's avatar | `brand/`, drawn by `brand/make.py` |
| Deploy | `docker-compose.yml`: the app, its own Postgres and hourly dumps; variables in `.env.example`. Photos and dumps lie in `DATA_DIR`: copy that folder to another machine |

```sh
./server/test.sh                       # all the server's tests, with a Postgres of their own (docker)
cd web && pnpm install && pnpm check && pnpm build
```

Sign-up is closed unless `SIGNUP=open`; `SIGNUP_ALLOW` lists who may make an account while it is closed.

## Licence

The code is free software under the [GNU Affero General Public License, version 3](LICENSE): take it, change it, run it; whoever runs a changed c41 as a site opens the changes too. The film tables are not code and keep the licences of their authors: `web/public/films/open` is CC BY-SA 4.0, `web/public/films/noncommercial` is CC BY-NC-SA 4.0 and may not be used commercially; c41 works without that folder.
