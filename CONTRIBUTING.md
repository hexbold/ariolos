# Contributing

Bug reports are welcome as [GitHub issues](https://github.com/hexbold/ariolos/issues). A report is most useful with the smallest `score.ly` that shows the problem, the command or the steps in Studio, and the output of `ariolos check`.

Pull requests are not accepted at present, because the project is licensed by a single copyright holder.

To run the tests, use `cargo test --workspace` in the repository root for the engine, and `npm test` and `npm run test:desktop` in `studio/` for the command and Studio. The Studio tests need the setup described in the [README](README.md#build-from-source).
