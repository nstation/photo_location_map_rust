# PhotoLocationMap

写真のEXIF情報からGPS座標を読み取り、撮影場所を地図上に表示するデスクトップアプリです。  
Rust、egui、OpenStreetMapを使用しています。

## ダウンロード

Windows版（Rust版）のリリースビルドはGitHub Releasesで配布しています。

- [最新リリースのページ](https://github.com/nstation/photo_location_map_rust/releases/latest)
- [PhotoLocationMap.exe を直接ダウンロード](https://github.com/nstation/photo_location_map_rust/releases/latest/download/PhotoLocationMap.exe)

## スクリーンショット

![サンプル写真の一覧と東京駅の撮影位置を表示した Rust 版の画面](docs/screenshot.png)

Windows 版でサンプル画像を読み込んだ画面です。地図データ © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright)

## 主な機能

- 写真またはフォルダのドラッグ＆ドロップ
- 「フォルダを開く」ボタンからのフォルダ選択
- サブフォルダを含む写真検索
- サムネイル付き写真一覧
- ファイル名・撮影日時による絞り込み
- EXIFの撮影日時、カメラ、GPS情報、各タグの表示
- GPS座標に基づく撮影位置の地図表示
- 撮影位置をGoogleマップで開く機能
- 読み込み処理の進捗表示と中止

## 対応形式

- JPEG（`.jpg`、`.jpeg`）
- WebP（`.webp`）

拡張子の大文字・小文字は区別しません。GPS情報を持たない写真も一覧とEXIF情報を表示できますが、撮影位置は表示されません。

## 使い方

1. `PhotoLocationMap.exe`（macOSでは `PhotoLocationMap.app`）を起動します。
2. 写真またはフォルダを画面へドラッグ＆ドロップするか、「フォルダを開く」を選択します。
3. 写真一覧から写真を選択すると、GPS情報がある場合は撮影位置が地図上に表示されます。
4. 「EXIF情報を表示」を押すと、選択した写真の詳細情報を別ウィンドウで確認できます。

フォルダを読み込む前に「サブフォルダを検索」のオン・オフを選択できます。写真一覧の表示後も、別の写真やフォルダをいつでもドラッグ＆ドロップできます。

## ビルド要件

- Rust（stable）
- Cargo
- Windows 10以降、またはmacOS 12以降
- 地図表示のためのインターネット接続

Rustをインストールしていない場合は、[rustup](https://rustup.rs/)からインストールしてください。

## Windowsでのビルド

`build_windows.bat`を実行します。

```bat
build_windows.bat
```

リリースビルド後、プロジェクト直下に `PhotoLocationMap.exe` が作成されます。

Cargoから直接ビルドする場合：

```powershell
cargo build --release
```

この場合の成果物は `target/release/photo-location-map.exe` です。

## macOSでのビルド

ターミナルから次を実行します。

```bash
chmod +x build_mac.command
./build_mac.command
```

リリースビルド、アイコン生成、アプリバンドル作成、ad-hocコード署名が実行され、プロジェクト直下に `PhotoLocationMap.app` が作成されます。

## 開発時の確認

```bash
cargo fmt -- --check
cargo check
cargo test
```

## 注意事項

- 地図にはOpenStreetMapを使用しています。
- 地図タイルの取得にはインターネット接続が必要です。
- 写真ファイルの内容は外部へアップロードしません。
- 「Googleマップで開く」は、選択した写真のGPS座標を既定のWebブラウザで開きます。
