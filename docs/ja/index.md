---
slug: ""
title: "クイックスタート"
description: "Bluefox をインストールし、1 分以内に Microsoft Word（.docx）ドキュメントの変換・検査・編集を始めましょう。"
section: "はじめに"
order: 1
---

Bluefox は、Microsoft Word（`.docx`）ドキュメントのための無料のオープンソースのレイアウトエンジンです。Word ファイルを編集し、Windows 版 Word と同じ位置で改行・改ページしてページを描画します。Word も Windows もないマシンで動きます。コマンドラインツール、コーディングエージェント向けの MCP サーバー、Rust ライブラリ、ブラウザ向けパッケージとして提供され、いずれも MIT ライセンスです。

このページでは、コマンドラインツール `bluefox` をインストールし、最初のドキュメントで使ってみます。所要時間は約 1 分です。まず空のファイルを作り、その段落と表を一覧します。次にファイルを PDF と PNG に変換し、構造を検査します。Bluefox のほかの使い方は、ページ下部の表から各ガイドに進めます。

## CLI をインストール

お使いのプラットフォームまたはパッケージマネージャーに合わせて選択してください。

### macOS & Linux

```sh
curl -LsSf https://github.com/osspakistan/bluefox | sh
```

### Windows（PowerShell）

```powershell
iex (irm https://github.com/osspakistan/bluefox)
```

### Rust（`cargo-binstall` または `cargo`）

```sh
cargo binstall bluefox-cli
# またはソースからビルド:
cargo install bluefox-cli
```

## 最初の 60 秒

空のドキュメントを作成し、ブロックアドレスを読み取り、PDF や PNG に変換して構造を検証します。

```sh
# 1. 空の .docx ファイルを作成
bluefox new report.docx --page letter

# 2. 段落や表をアドレス付きで一覧表示（p1, t1/r1/c1/p1, ...）
bluefox read report.docx

# 3. PDF またはページ PNG としてレンダリング
bluefox convert report.docx --to pdf --outdir out
bluefox convert report.docx --to png --pages 1 --dpi 144 --outdir out

# 4. OOXML の構造と参照整合性を検証
bluefox check report.docx
```

## 用途に合った連携方法を選ぶ

| インターフェース         | パッケージ / コマンド                    | 最適な用途                                                                 |
| ------------------------ | ---------------------------------------- | -------------------------------------------------------------------------- |
| **CLI**                  | `bluefox`                                | `.docx` の PDF/PNG 変換、スクリプトによる編集、視覚的差分比較、CI での検証 |
| **コーディングエージェント（MCP）** | `bluefox mcp --allow .`                  | Claude Code、Cursor、Codex に構造化された Word の読み取り・編集・レンダリングツールを提供 |
| **Rust ライブラリ**      | `cargo add bluefox`                     | レイアウト、PDF エクスポート、DOCX 編集を Rust サービスに直接組み込む      |
| **ブラウザ & React**     | `@bluefox/docs-react`, `@bluefox/core` | WebAssembly を使いブラウザ上で `.docx` ファイルをローカルにレンダリング    |
| **機能マトリクス**       | [機能カバレッジ](https://github.com/osspakistan/bluefox) | Word 機能、グラフ、数式、各種文字体系の対応状況を詳しく確認                |

## Microsoft Word との比較検証

特定の `.docx` ファイルが Windows 版 Microsoft Word と比べて Bluefox でどうレンダリングされるか確認したい場合は、[Fidelity Check](https://github.com/osspakistan/bluefox) にファイルをドロップしてページ単位のピクセル比較を行えます。また、[Bluefox Docs](https://github.com/osspakistan/bluefox) でブラウザ上のローカルレンダリングを試すこともできます。
