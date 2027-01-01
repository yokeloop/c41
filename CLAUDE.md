# c41

What it is: `README.md`. Grown out of the editor of grain (`yokeloop/zerno`); grain itself stays as it is.

- Everything people see, code, commits and files are in English. Commit straight to `main`, `type(scope): sentence`, no attribution trailers, after `./server/test.sh` and `pnpm check` pass.
- No secret, no machine name and no address of a server in the repository: it is public. They live in Dokploy.
- No `ports:` in `docker-compose.yml`. The rules of `svc-*` services apply (`yokeloop/svc-registry`, `docs/conventions.md`).
- A route that needs a person takes `Visitor`; every query for someone's data is limited by their id and has a test with a second person.
- The engine exists twice and must stay one: a change in `web/src/ed/gl` or `web/src/ed/edit.ts` goes into `server/src/engine.rs` and `server/src/edit.rs` in the same commit, with `ENGINE` raised. Check both on the same photos: the mean difference stays near 1 of 255.
- A roll has a look, as a film has its colour (`rolls.look`). Photos with `own = false` wear it; it is written into their `edit`, so everything else reads one edit. Settings changed by hand make a photo `own` and nothing changes it by itself any more; a turn, a crop and leaving out do not count; the roll's settings given again make it follow the roll. The rule stands twice: `save` in `server/src/studio.rs` and `ownAfter` in `web/src/ed/edit.ts`.
- The page is also an installed app (`web/sw.js`). A new `GET` of the API that a screen needs without a connection goes into the list there; whatever a person does goes through `saves` or `load`, which keep it on the device until the server has it. Inside Telegram the worker does not run.
- No scripts of others on the page; backgrounds are pure black.
- Films and presets carry neutral names, no brands; each folder of film tables keeps its own licence.
