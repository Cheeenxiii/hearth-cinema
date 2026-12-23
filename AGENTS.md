# AGENTS.md

Working rules for agents and humans. Those of [Hearth](https://github.com/Cheeenxiii/hearth/blob/main/AGENTS.md) apply; these are specific to this repository.

- The interface follows Hearth's [design system](https://github.com/Cheeenxiii/hearth/blob/main/docs/design/design-system.md) through the `Hearth.Design` module, whose revision `Cargo.toml` pins.
- A viewer never reads the name or the vocabulary of a media server or of a codec.
- A controller left on a sofa never loses the viewer's place: `src/buttons.rs` and `src/playback.rs` hold the rules, and tests press buttons at random.
- The application also has to live outside Hearth: whatever comes from Hearth (its socket, launch settings, sleep, keyboard) is optional and stays behind one module, and nothing else asks whether Hearth is there.
- What the player shows and does is decided in `src/playback.rs`, without Qt or libmpv. The QML draws it, and libmpv obeys it.

## Verification

```sh
reuse lint
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo test --locked --test controller -- --ignored   # needs /dev/uinput; run in CI
cargo deny check
```

Known in tests without a GPU: libmpv 0.37 draws black or dotted pictures with Mesa's software renderer, outside this program too, and libva 2.20 crashes under a Wayland compositor without a DRM device (fixed in 2.21).
