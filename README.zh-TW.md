# AudIoSwitch

[English](README.md) · **繁體中文** · [日本語](README.ja.md) · [Deutsch](README.de.md) · [Français](README.fr.md) · [Español](README.es.md)

**多組音訊裝置，多種使用情境，一鍵切換。**

工作時用桌面喇叭，開會時換上耳機，玩遊戲時改用獨立麥克風？AudIoSwitch 讓你把每組 Windows 預設輸出和輸入存成一個音訊情境（Profile）。

設定快捷鍵後，就能像用 `Alt+Tab` 切換視窗一樣，按住預覽，放開套用。看電影時只想把聲音送到電視，也可以讓麥克風維持原狀。

[**下載最新版 Windows x64 免安裝版**](https://github.com/AwinHuang/AudIoSwitch/releases/latest) · 在 **Assets** 選擇檔名以 `-windows-x64.zip` 結尾的檔案。

![AudIoSwitch 的 Switcher 顯示工作、會議、遊戲與電影四組音訊裝置](docs/assets/readme/zh-TW/switcher-light.png)

「工作」已套用，放開快捷鍵就會切換到藍綠色外框標示的「會議」。畫面使用模擬裝置。

[深色模式](docs/assets/readme/zh-TW/switcher-dark.png) · [情境主畫面](docs/assets/readme/zh-TW/profiles.png) · [情境編輯器](docs/assets/readme/zh-TW/editor.png)

<details>
<summary>觀看從工作切換到遊戲再切回的示範 (GIF)</summary>

![先預覽「會議」，再移到「遊戲」並套用。接著反向切回「工作」。](docs/assets/readme/zh-TW/switcher.gif)

</details>

[安裝](#安裝) · [第一次切換](#第一次切換) · [設定快捷鍵](#設定快捷鍵) · [常見問題](#常見問題)

## 安裝

已在 Windows 11 x64 上建置與測試，部分實體裝置情境仍在驗證中。[查看測試範圍](docs/VALIDATION.md)

### 使用 Portable ZIP

1. 開啟 [GitHub Releases](https://github.com/AwinHuang/AudIoSwitch/releases)，在所需版本的 **Assets** 下載 `AudIoSwitch-v版本號-windows-x64.zip`。
2. 解壓縮到有寫入權限的資料夾，開啟 `AudIoSwitch.exe`。程式預設會把設定存放在 EXE 旁。

同名的 `.zip.sha256` 可用來[核對下載檔](docs/RELEASING.md#核對下載檔)。**Source code (zip)** 和 **Code → Download ZIP** 只有原始碼，需依下方步驟建置。

### 顯示語言

在「設定 → 一般 → 顯示語言」選擇「跟隨系統」或指定語言，再按「儲存設定」立即生效。六種語言皆可離線使用。

### 從原始碼建置

1. 安裝 Visual Studio Build Tools，勾選「使用 C++ 的桌面開發」，確認包含 MSVC 和 Windows SDK。接著用 [rustup](https://rustup.rs/) 安裝 Rust 的 MSVC 工具鏈。
2. 從 GitHub 選 **Code → Download ZIP** 並解壓縮，或用 Git 複製專案。
3. 在含有 `Cargo.toml` 的資料夾開啟 PowerShell，執行以下指令。

   ```powershell
   cargo build --release --locked
   ```
4. 將 `target\release\AudIoSwitch.exe` 複製到有寫入權限的獨立資料夾，再開啟程式。這樣日後執行 `cargo clean` 時就能保留設定。

## 第一次切換

假設 Windows 目前正使用桌面喇叭和 USB 麥克風。先把這組裝置存起來，開完會就能切回來。

1. 在「情境」主畫面按「從目前裝置建立」，將名稱改成「工作」，確認輸出和輸入後按「儲存」。
2. 在「工作」旁按「複製」，將副本命名為「會議」。
3. 在「輸出」旁按「選擇裝置」，點選耳機。再到「輸入」選擇耳機麥克風。
4. 按「儲存」，再按「會議」旁的「套用」。確認主視窗顯示「已套用」，並核對輸出和輸入。會議結束後，按「工作」旁的「套用」即可切回。

**「儲存」只會記下情境，按「套用」才會切換。** 也可以在尚未套用前按主視窗底部的「預覽」開啟 Switcher，再按 `Esc` 取消，試用過程不會變更 Windows 的音訊設定。

> 如果開會時一定要用 USB 麥克風，請在「輸入」指定它。若只想切換耳機，沿用當下的麥克風，請選「維持原狀」。

## 設定快捷鍵

快捷鍵預設關閉。在「設定」的「快速切換」旁按「錄製」，按下想用的組合，再按「儲存設定」。可用 `Ctrl`、`Alt` 或兩者搭配一個英文字母或數字。

以下以 `Ctrl+Alt+J` 為例。

| 想做什麼     | 按鍵操作                                              |
|----------|---------------------------------------------------|
| 切到下一組    | 快速按下並放開 `Ctrl+Alt+J`                              |
| 切到上一組    | 快速按下並放開 `Ctrl+Alt+Shift+J`                        |
| 先看裝置再決定  | 按住 `Ctrl+Alt`，按一下 `J` 叫出 Switcher。繼續按 `J` 或用方向鍵選擇 |
| 套用預覽中的情境 | 放開 `Ctrl+Alt` 或按 `Enter`                          |
| 取消預覽     | 先按 `Esc`，再放開其他按鍵                                  |

- **直接切到指定情境**　在「會議」旁按「編輯」，設定「專屬快捷鍵」，例如 `Ctrl+Alt+2`，再按「儲存」。
- **調整切換順序**　預設依建立順序循環。拖曳情境左側的把手就能排序。想先看到最近使用的情境，可按主視窗底部的「固定順序」切換模式。
- **用滑鼠切換**　按一下系統匣圖示就能選情境，按兩下可叫回主視窗。

## 個人化

如果「會議」和「遊戲」共用同一副耳機，可以為兩張卡片選不同的圖示，方便切換時辨認。

- **單一情境**　在「編輯 → 情境圖示」選擇內建圖示或按「匯入圖片」，確認預覽效果後按「儲存」。
- **共用裝置**　在「裝置管理」替耳機或麥克風換圖，所有使用該裝置的情境都會立即更新。

## 常見問題

### 為什麼會議軟體還在用原本的麥克風？

AudIoSwitch 只切換 Windows 的一般預設輸入與輸出，不主動修改預設通訊裝置或個別應用程式的裝置設定。請先檢查會議軟體是否指定了某支麥克風，並將它改為跟隨系統預設。若正在通話，能否立即切換取決於該軟體。[更多音訊排查步驟](docs/TESTING.md#除錯流程)

### 耳機離線或畫面顯示「有差異」怎麼辦？

耳機離線時，其他可用的裝置仍可能切換。重新連線後，按「重新套用」即可再試。若你剛在 Windows 手動換了裝置，程式會保留這次變更，不會立刻切回去。

### 關閉視窗後，快捷鍵還能用嗎？

預設按 × 會縮到系統匣，快捷鍵仍可使用。要完全結束，請在系統匣圖示按右鍵，選「結束 AudIoSwitch」。

### 如何決定下次啟動時使用哪組裝置？

正常啟動時，AudIoSwitch 會套用上次選取的情境一次。按「取消選擇」可保留目前的 Windows 裝置，並停止下次啟動時自動套用。若要登入後自動執行，可在「設定」開啟「登入 Windows 時啟動」，再按「儲存設定」。

## 更新、備份與換機

- **更新程式**　先結束 AudIoSwitch，只替換 EXE，保留 `AudIoSwitch.toml`、圖片與其他設定檔。
- **備份設定**　儲存變更後，選「設定 → 匯出 ZIP」。備份未加密，內含情境名稱、裝置 ID 與使用中的自訂圖片，請妥善保存。
- **還原到新電腦**　選「設定 → 從 ZIP 還原」，確認差異後會取代目前設定，包含顯示語言，並保留本機資料目錄與登入啟動偏好。若找不到舊裝置，可到「裝置管理 → 重新對應」一次更新所有使用該裝置的情境。還原與重新對應都不會立即切換音訊，確認後再按「套用」或「重新套用」。

更多細節請見[自訂圖示與備份還原](docs/CONFIGURATION.md#v11-個人化與還原)、[資料目錄與設定復原](docs/CONFIGURATION.md#寫入搬移與復原)及[完整操作說明](docs/UI-UX.md)。

## 開發與授權

AudIoSwitch 使用 Rust、GPUI 與 Win32 開發。[多語言指南](docs/I18N.md) · [程式架構](docs/ARCHITECTURE.md) · [Windows Audio 整合](docs/AUDIO.md) · [測試指南](docs/TESTING.md) · [發版指南](docs/RELEASING.md) · [驗收進度](TODO.md)

AudIoSwitch 採用 [MIT License](LICENSE)。線條圖示來自 [Tabler Icons v3.34.1](https://github.com/tabler/tabler-icons/tree/v3.34.1)，另有[原作者的 MIT License](assets/tabler/LICENSE)。散布程式時請一併附上這兩份授權文件。
