# AGENTS.md

Working rules for agents and humans. Those of [Hearth](https://github.com/Cheeenxiii/hearth/blob/main/AGENTS.md) apply; these are specific to this repository.

- The interface follows Hearth's [design system](https://github.com/Cheeenxiii/hearth/blob/main/docs/design/design-system.md) through the `Hearth.Design` module, whose revision `Cargo.toml` pins.
- A viewer never reads the name or the vocabulary of a media server or of a codec. They only read those that help them find their way in the application of the server, while they link it (`LinkView.qml`).
- A controller left on a sofa never loses the viewer's place: `src/buttons.rs` and `src/playback.rs` hold the rules, and tests press buttons at random.
- The application also has to live outside Hearth: whatever comes from Hearth (its socket, launch settings, sleep, keyboard) is optional and stays behind one module, and nothing else asks whether Hearth is there.
- What the player shows and does is decided in `src/playback.rs`, without Qt or libmpv. The QML draws it, and libmpv obeys it.
- A new or changed string of the interface comes with its translations, as in Hearth ([ADR 0030](https://github.com/Cheeenxiii/hearth/blob/main/docs/adr/0030-interface-translations.md)): `cargo xtask translations update`, then fill in `translations/`. A file is named by its language alone (`fr`), and serves every region. The interface follows the language of the system, which is not that of the voices or the subtitles.

## Verification

```sh
reuse lint
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo xtask translations check   # every string in every language; `update` extracts new ones
cargo test --workspace --locked
cargo test --locked --test controller -- --ignored   # needs /dev/uinput; run in CI
cargo deny check
```

Known in tests without a GPU: libmpv 0.37 draws black or dotted pictures with Mesa's software renderer, outside this program too, and libva 2.20 crashes under a Wayland compositor without a DRM device (fixed in 2.21).
