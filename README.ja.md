# AudIoSwitch

[English](README.md) · [繁體中文](README.zh-TW.md) · **日本語** · [Deutsch](README.de.md) · [Français](README.fr.md) · [Español](README.es.md)

**仕事も会議もゲームも、音声デバイスをひとつのショートカットで切り替え。**

仕事はスピーカー、会議はヘッドセット、ゲームは専用マイク。Windows の既定の出力と入力をセットでプロファイルに保存できます。`Alt+Tab` のように押したまま選び、離すと適用。映画を見るときはマイクを変えずにテレビから音を出せます。

[**Windows x64 ポータブル版をダウンロード**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · **Assets** で末尾が `-windows-x64.zip` のファイルを選んでください。

![仕事、会議、ゲーム、映画の音声設定を並べた Switcher](docs/assets/readme/ja/switcher-light.png)

「仕事」が適用中です。キーを離すと、青緑の枠で囲まれた「会議」に切り替わります。画面には模擬デバイスを使用しています。

[ダークモード](docs/assets/readme/ja/switcher-dark.png) · [プロファイル一覧](docs/assets/readme/ja/profiles.png) · [プロファイルの編集](docs/assets/readme/ja/editor.png)

<details>
<summary>仕事からゲームに切り替えて戻す操作を見る (GIF)</summary>

![「会議」をプレビューし、「ゲーム」に移動して適用します。次に逆方向へ移動し、「仕事」に戻します。](docs/assets/readme/ja/switcher.gif)

</details>

[インストール](#インストール) · [初めての切り替え](#初めての切り替え) · [ショートカット](#ショートカット) · [カスタマイズ](#カスタマイズ) · [よくある質問](#よくある質問) · [更新とバックアップ](#更新とバックアップ) · [開発とライセンス](#開発とライセンス)

## インストール

Windows 11 x64 でテスト済みです。一部の実機構成は検証中です。[Releases](https://github.com/AwinHuang/AudIoSwitch/releases) の ZIP を書き込み可能なフォルダーに展開し、`AudIoSwitch.exe` を起動します。設定は既定で EXE と同じ場所に保存されます。同名の `.zip.sha256` で照合できます。**Source code (zip)** と **Code → Download ZIP** はソースのみです。

**表示言語**　「設定 → 一般 → 表示言語」で「日本語」または「システムに合わせる」を選び、「設定を保存」を押すとすぐに反映されます。全 6 言語をオフラインで使用できます。

### ソースからビルド

Visual Studio Build Tools の「C++ によるデスクトップ開発」、MSVC、Windows SDK をインストールし、[rustup](https://rustup.rs/) で Rust の MSVC ツールチェーンを導入します。ソースをクローンまたは展開し、`Cargo.toml` のある場所で PowerShell から `cargo build --release --locked` を実行します。`cargo clean` で設定が消えないように、`target\release\AudIoSwitch.exe` を別の書き込み可能なフォルダーにコピーして起動します。

## 初めての切り替え

1. スピーカーと USB マイクを使用中に「プロファイル → 現在のデバイスから作成」を押し、「仕事」と名付けます。入出力を確認して「保存」を押します。
2. 「仕事」の「複製」を押して「会議」と名付けます。「出力」と「入力」の「デバイスを選択」でヘッドセットとそのマイクを選びます。今のマイクを使い続ける場合は入力を「変更しない」にします。
3. 「保存」だけでは切り替わりません。「プレビュー」で Switcher を開き、`Esc` で変更せずに戻れます。
4. 「会議」の「適用」を押して「適用済み」と入出力を確認します。会議後は「仕事」の「適用」で戻します。

## ショートカット

初期状態では無効です。「設定 → クイック切替」の「記録」を押し、Ctrl、Alt または両方と英数字 1 文字を押して「設定を保存」します。

- `Ctrl+Alt+J` を登録した場合、短く押すと次へ、`Ctrl+Alt+Shift+J` で前へ移動します。
- `Ctrl+Alt` を押したまま `J` でプレビューし、再度 `J` または矢印キーで選びます。修飾キーを離すか `Enter` で適用、離す前に `Esc` でキャンセルします。
- 「編集 → 専用キー」に `Ctrl+Alt+2` などを設定して「保存」すると直接切り替えられます。
- 左のハンドルをドラッグして並べ替えます。「固定順」を押すと「最近使用」に変わります。トレイアイコンをクリックして選択、ダブルクリックで画面に戻ります。

## カスタマイズ

「編集 → アイコン」で内蔵アイコンを選ぶか「画像を読み込む」を押し、「保存」します。「デバイス管理」で変更した画像は、そのデバイスを使う全プロファイルに即時反映されます。

## よくある質問

- **会議でマイクが変わらないときは？** Windows の通常の既定デバイスだけを変更します。既定の通信デバイスやアプリ個別の指定は変わりません。会議アプリでシステムの既定値を選んでください。通話中の切り替えはアプリによります。
- **オフラインや不一致の場合は？** 使用可能な側だけ切り替わる場合があります。再接続して「再適用」してください。Windows で手動変更した内容は維持されます。
- **閉じても使えますか？** 既定では × でトレイに格納し、キーは有効です。終了はトレイを右クリックして「AudIoSwitch を終了」を選びます。
- **起動時は？** 通常起動時に前回の選択を一度適用します。「選択解除」で現在のデバイスを保ち次回の適用を止めます。自動起動は「Windows サインイン時に起動」を有効にし「設定を保存」します。

## 更新とバックアップ

終了後、EXE だけを交換し、`AudIoSwitch.toml`、画像、設定を残します。変更を保存し、「設定 → ZIP に書き出す」を選びます。名前、デバイス ID、使用画像を含む暗号化されていない ZIP は安全に保管してください。

「ZIP から復元」で差分を確認し、言語を含めて設定を置き換えます。ローカルフォルダーと自動起動の設定は維持されます。移行後に見つからないデバイスは「デバイス管理 → 再割り当て」で更新します。どちらも音声はすぐには変わりません。確認して「適用」または「再適用」します。

## 開発とライセンス

Rust、GPUI、Win32 を使用しています。技術資料は繁体字中国語です。 [ARCHITECTURE](docs/ARCHITECTURE.md) · [AUDIO](docs/AUDIO.md) · [CONFIGURATION](docs/CONFIGURATION.md) · [UI-UX](docs/UI-UX.md) · [I18N](docs/I18N.md) · [TESTING](docs/TESTING.md) · [VALIDATION](docs/VALIDATION.md) · [RELEASING](docs/RELEASING.md) · [TODO](TODO.md)

本体は [MIT License](LICENSE) です。[Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1) には[別の MIT License](assets/tabler/LICENSE) が適用されます。再配布時は両方を同梱してください。
