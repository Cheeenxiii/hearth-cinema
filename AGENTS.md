# AGENTS.md

Working rules for agents and humans. Those of [Hearth](https://github.com/hearth-console/hearth/blob/main/AGENTS.md) apply; these are specific to this repository.

- `kit/` holds what the applications of Hearth have in common. A part enters it when a second application needs it, in a pull request that only moves it, and it never knows what an application is for. It does not tie playing to a window, nor take a hidden window for one that has stopped.
- `kit-ui/` holds what their interfaces have in common, under the same rules: the `Hearth.Kit` QML module, and what stands behind it. `kit/` never depends on Qt nor on `hearth-design`, for the programs that have neither.
- Hearth Cinema is at the root for now, and Hearth Reader in `reader/`, which has [rules of its own](reader/AGENTS.md).
- The applications have one version, the `version` of the root `Cargo.toml`, and are released together by the `Release` workflow, under one tag. A new application takes both from its first release. `changelog/en.md` tells, under the number of the next one, what a player notices in it, in their words: a pull request adds its own lines, there and in its translations beside it. The page of the release shows them, and so do the applications before an update, without its headings: a line that is true of one system names it.
- What is the same in every application, words and buttons included, is in [docs/interface.md](docs/interface.md).
- The interface follows Hearth's [design system](https://github.com/hearth-console/hearth/blob/main/docs/design/design-system.md) through the `Hearth.Design` module, whose revision `Cargo.toml` pins.
- A viewer never reads the name or the vocabulary of a media server or of a codec. They only read those that help them find their way in the application of the server, while they link it (`LinkView.qml`).
- Everything is reached and left with a controller alone. A new screen joins the walk of its application in `tests/controller/`.
- A controller left on a sofa never loses the viewer's place: `hearth-controller` and `src/playback.rs` hold the rules, and tests press buttons at random.
- The application also has to live outside Hearth: whatever comes from Hearth (its socket, launch settings, sleep, keyboard) is optional and stays behind one module, and nothing else asks whether Hearth is there.
- What the player shows and does is decided in `src/playback.rs`, without Qt or libmpv. The QML draws it, and libmpv obeys it.
- A new or changed string of the interface comes with its translations, as in Hearth ([ADR 0030](https://github.com/hearth-console/hearth/blob/main/docs/adr/0030-interface-translations.md)): `cargo xtask translations update`, then fill in the `translations/` of the crate. A file is named by its language alone (`fr`), and serves every region. The interface follows the language of the system, which is not that of the voices or the subtitles.

## Verification

```sh
reuse lint
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo xtask translations check   # every string in every language; `update` extracts new ones
cargo test --workspace --locked
cargo deny check
tests/controller/walk.py         # Linux: the applications, screen after screen, with the buttons of a controller alone
```

`CI` runs these on every push to a pull request, except for the security advisories, which it reads every week. The packages for Linux, Windows, Android and the Kindle take about forty minutes of the machines that all the repositories of Hearth share, so a pull request has them once it is ready: open it as a draft, and mark it ready when its review is done and `CI` is green. Each later push builds them again: put fixes together in one push, and merge once they pass. `main` builds them once a night, and after a merge only when the packaging or its workflows change (for the Kindle, the locked crates too).

Known in tests without a GPU: the libmpv of a distribution draws black or dotted pictures now and then, which `packaging/mpv-scaler-lut.patch` corrects in the packages, and libva 2.20 crashes under a Wayland compositor without a DRM device (fixed in 2.21).
