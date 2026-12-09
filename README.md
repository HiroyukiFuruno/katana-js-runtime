# katana-js-runtime

KRR v0.4.26 の commit `e48463b05508d2562193407d2147633b5e546f5c` から、
`vendor/private-v8`、`src/v8_script.rs`、build用の `src/system/process.rs` を移植したローカル候補です。
vendor内の変更はテスト初期化の接続、テスト用の再公開範囲、inspectorの可視性、既存テストのcrate名の更新です。

この候補は、V8のnative archive/binding取得・checksum・link設定、V8 platform初期化、コンテキスト作成、スクリプト評価を扱います。
Mermaid/Draw.io/MathJaxのasset、font/color/geometry/SVG bridge、DOM、HTML runtime、renderer/output契約は含みません。

`e48463b` の `src/markdown/diagram_js_runtime.rs` から、スクリプト型、評価、Promise解決、例外、割り当てエラーの処理を移植しました。実行関数の本体は元と同じです。コンテキスト内への描画コールバック登録は利用側が担当します。コールバック登録に固有の既存テストも利用側に残します。

候補内のbuild接続は `build.rs`、移植したsystem process adapterは `src/system_process.rs` です（元のKRR配置 `src/system/process.rs` と混同しないよう、候補の物理パスを正本とします）。

macOS arm64でnative archiveとbindingを使ってコンパイル・リンクし、既存由来の26件とコンテキスト評価の契約2件、Clippy、整形が成功しました。
各rendererとの組み合わせ、Linux・Windows、ネイティブ資産の切替条件は統合段階の検証対象です。
