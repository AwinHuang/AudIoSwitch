# 發布 Windows 免安裝版

[回到 README](../README.md) · [Windows Release workflow](../.github/workflows/release.yml) · [執行紀錄](https://github.com/AwinHuang/AudIoSwitch/actions/workflows/release.yml) · [下載頁](https://github.com/AwinHuang/AudIoSwitch/releases)

一般推送到 `main` 不會發版。推送 `v主版號.次版號.修訂號` 格式的 Git tag 時，GitHub Actions 會建置該 tag 指向的 commit。三段版號都必須是數字，並與 `Cargo.toml` 一致。帶有 `-beta` 或 `-rc` 等後綴的 tag 不會觸發發版。

每次成功發布的版本都會設為 **Latest**，包括 `v0.x.y`。請依版本順序推送，避免補發舊版時取代[最新版下載頁](https://github.com/AwinHuang/AudIoSwitch/releases/latest)的內容。

```text
Run workflow ---+
                +--> Windows x64 --> test --> build --> ZIP + SHA-256 --> Artifact
git push tag ---+                                                            |
                                                          tag push only -----+--> Release
```

## 先試跑

在 **Actions → Windows Release → Run workflow** 選擇分支並執行。成功後，從該次執行的 **Artifacts** 下載 `windows-x64`，解開外層壓縮檔就能取得 Portable ZIP 和校驗檔。Artifact 保留 7 天。手動試跑會略過 `publish`，可先解壓縮做[實機驗收](TESTING.md)。預設測試不涵蓋真實音訊切換、播放或收音。

## 發布下一版

以 `0.1.2` 為例，先在準備發版的 `main` 將 `Cargo.toml` 的 `[package].version` 改成 `0.1.2`。執行以下指令更新 `Cargo.lock` 並檢查差異。每一步成功後再繼續。

```powershell
cargo check
git diff -- Cargo.toml Cargo.lock
cargo test --release --locked
git add Cargo.toml Cargo.lock
git commit -m "Bump version to 0.1.2"
git push origin main
```

確認 `git log -1` 顯示要發布的 commit，再建立並推送單一 tag。只有最後一行會觸發自動發布。請勿預先在 GitHub 建立同名 Release。

```powershell
git log -1
git tag -a v0.1.2 -m "AudIoSwitch v0.1.2"
git push origin refs/tags/v0.1.2
```

到 **Actions** 查看 `build` 和 `publish`。成功後確認首頁的 **Releases** 指向新版本，並在 **Assets** 核對 ZIP 和 SHA-256。

## 核對下載檔

將 ZIP 與同名的 `.sha256` 下載到同一資料夾，在該處開啟 PowerShell。依下載版本替換檔名。

```powershell
$zip = 'AudIoSwitch-v0.1.1-windows-x64.zip'
$expected = (Get-Content -LiteralPath "$zip.sha256" -Raw).Split(' ')[0]
(Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -eq $expected
```

結果應為 `True`。若為 `False`，請勿執行，先確認版本並重新下載。SHA-256 可核對檔案內容。此流程未替 EXE 加上 Windows Code Signing 簽章。

## 發布失敗時

- **找不到執行紀錄**　確認 Actions 已啟用，tag 的 commit 包含 workflow，且已將符合格式的 tag 推送至 GitHub。只有本機 tag 不會觸發。
- **測試或版本檢查失敗**　查看第一個失敗步驟。若需修改程式，修正後以新版本和新 tag 發布，避免移動已公開的 tag。
- **網路暫時中斷**　先檢查 Releases 是否留下未完成的 Draft，確認沒有同名 Release 衝突後，可在原執行紀錄選 **Re-run failed jobs**。
- **出現 403**　檢查 repository 或組織的 Actions 政策。只有 `publish` job 使用 `contents: write`。GitHub 自動提供 `GITHUB_TOKEN`，無須建立個人 Token 或把密鑰放進程式碼。多人協作時，建議用 Tag ruleset 限制誰能建立、移動或刪除 `v*`。
