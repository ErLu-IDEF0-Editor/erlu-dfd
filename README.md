# erlu DFD

erlu DFD edits logical data-flow diagrams in Gane–Sarson or Yourdon–DeMarco notation. Build and decompose processes, define data in the dictionary, and validate flows across diagram levels. The editor reads existing ``.dfd`` models and exports SVG, PDF and Markdown.

## Run

```sh
cargo run --release -- examples/order-fulfilment.dfd
trunk serve
```

The browser build runs at ``http://127.0.0.1:8081/``. Run ``trunk build --release --locked`` to generate the static site in ``dist/web``.

- [Modeling guide](docs/dfd.md)
- [MCP and browser automation](docs/ai.md)
- [Example document](examples/order-fulfilment.dfd)

## Check

```sh
cargo test --workspace --locked
cargo build --locked
python3 scripts/test_mcp.py
npm --prefix web ci
trunk build --release --locked
npm --prefix web test
```

The project originated in the [erlu repository](https://github.com/ErLu-IDEF0-Editor/erlu) and is licensed under LGPL-3.0-or-later. Font licenses are in [assets/fonts](assets/fonts).
