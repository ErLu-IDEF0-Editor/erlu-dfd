# erlu DFD

erlu DFD edits logical data-flow diagrams in Gane–Sarson or Yourdon–DeMarco notation. Build and decompose processes, define data in the dictionary, and validate flows across diagram levels. The editor reads existing ``.dfd`` models and exports SVG, PDF and Markdown.

## Desktop downloads

Get the tested Linux x86_64 archive, Windows x64 ZIP, or universal macOS ZIP
from [GitHub Releases](https://github.com/ErLu-IDEF0-Editor/erlu-dfd/releases/latest).

## Run

```sh
cargo run --release -- examples/order-fulfilment.dfd
trunk serve
```

The [online editor](https://erlu-idef0-editor.github.io/erlu-dfd/) is deployed from `main` by GitHub Actions after the browser tests pass. The local browser build runs at ``http://127.0.0.1:8081/``. Run ``trunk build --release --locked`` to generate the static site in ``dist/web``.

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

## License

erlu DFD originated in the [erlu repository](https://github.com/ErLu-IDEF0-Editor/erlu). The project source is available under the [Apache License, Version 2.0](LICENSE). Bundled fonts retain their [original licenses](assets/fonts/README.md). See [NOTICE](NOTICE) for attribution.
