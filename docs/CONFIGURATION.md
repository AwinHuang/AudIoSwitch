# Portable 設定檔與資料管理

[文件首頁](../README.md) / [產品需求](PRD.md) / [開發順序](ROADMAP.md)

使用者預設可以把整個程式目錄帶走。想把設定放在同步資料夾時，只要指定資料目錄。主要設定集中在 `AudIoSwitch.toml`，不依賴帳號或雲端服務。

## 如何找到資料

```text
Default                              Custom
AudIoSwitch/                         AudIoSwitch/
|-- AudIoSwitch.exe                  |-- AudIoSwitch.exe
|-- AudIoSwitch.toml                 +-- location.toml
|-- AudIoSwitch.toml.bak (optional)           |
+-- icons/ (optional)                        v
                                     Data/
                                     |-- AudIoSwitch.toml
                                     |-- AudIoSwitch.toml.bak (optional)
                                     +-- icons/ (optional)
```

1. 從 EXE 所在目錄尋找 `location.toml`，不依賴啟動程序的工作目錄。
2. 沒有指引檔就使用 EXE 所在目錄。只有選用自訂位置時才建立指引檔，內容只有 `data_dir`。
3. 相對資料路徑以 EXE 目錄為基準。寫入指引前先解析 EXE 和所選目錄的實際路徑，避免 Windows 路徑大小寫不同時誤存絕對路徑。若資料放在 EXE 下的子目錄，保留相對路徑，整個目錄一起搬移後仍能載入。圖示路徑則相對於資料目錄。
4. 預設不在 `%APPDATA%` 或 `%LOCALAPPDATA%` 建立另一份設定。

`location.toml` 範例使用 TOML literal string，保留 Windows 路徑中的反斜線。

```toml
data_dir = 'D:\Settings\AudIoSwitch'
```

如果 USB 磁碟未連線、資料目錄無法讀取，或指引檔指向的主檔遺失，提示實際路徑，提供「重試」、「選擇其他目錄」及「使用預設目錄」。在使用者決定前保留原指引，不覆寫、不自動建立空設定，也不套用舊副本。若無法寫入指引檔，明確告知無法持久保存該路徑。

## 主檔範例

以下為 Schema 1 的兩個 Profile 範例。裝置 ID 和快捷鍵皆為示意。v1.1 的 `devices` 欄位可省略。

```toml
schema_version = 1

[general]
language = "auto"
start_with_windows = false
start_minimized = true
minimize_to_tray = true
debug_logging = false
retry_startup_devices = false
selected_profile = "meeting"

[appearance]
theme = "system"
animation = "system"
show_osd = true
osd_duration_ms = 1000

[hotkeys]
switch_profile = "Alt+A"
order = "fixed"

[notifications]
profile_mismatch = true
device_unavailable = true

[[profiles]]
id = "work"
name = "工作"
icon = "monitor"
include_in_switcher = true

[profiles.output]
mode = "endpoint"
endpoint_id = "example-speakers"
last_known_name = "桌面喇叭"

[profiles.input]
mode = "keep_current"

[[profiles]]
id = "meeting"
name = "會議"
icon = "headset"
include_in_switcher = true
hotkey = "Ctrl+Alt+2"

[profiles.output]
mode = "endpoint"
endpoint_id = "example-headphones"
last_known_name = "無線耳機"

[profiles.input]
mode = "endpoint"
endpoint_id = "example-usb-mic"
last_known_name = "桌面麥克風"

[[devices]]
endpoint_id = "example-headphones"
icon = "icons/headphones.png"
```

### 開發版設定

`general.language` 可填 `auto`、`en`、`zh-TW`、`ja`、`de`、`fr` 或 `es`。舊設定與舊 ZIP 缺少欄位時採用 `auto`，讀取時不會因補預設值而重寫檔案。未知字串會保留，介面暫用英文。切換資料目錄或還原 ZIP 會採用載入的語言，確認前會顯示生效語言。詳見[多語言指南](I18N.md)。

未設定 `hotkeys.order` 時使用 `fixed`，依 `[[profiles]]` 陣列順序切換。確認選擇會更新 `general.selected_profile` 和 `general.recent`，不改動陣列。只有 `mru` 模式會用最近使用紀錄排列 Switcher。舊檔若已明列 `order = "mru"`，更新 EXE 後仍沿用，可在[快速切換](UI-UX.md#順序與邊界)改回固定順序。

| 操作 | 相關設定 | 實際行為 |
| --- | --- | --- |
| 按最小化 | 無 | Tray 圖示可用時隱藏視窗，否則保留工作列入口 |
| 按 X | `general.minimize_to_tray` | 預設為 `true`，縮到 Tray。設為 `false` 或圖示無法建立時結束程式 |
| 登入時啟動 | `general.start_with_windows` | 預設關閉。啟用後以 `--login` 啟動 |
| 登入時隱藏主視窗 | `general.start_minimized` | 預設開啟。只在 `--login` 且無須復原設定時生效，無 Tray 時顯示視窗 |

程式在使用者變更登入啟動偏好或確認修復時，更新目前帳號的 Windows Run 項目。首次需要發送差異提醒時，會在目前帳號登錄 `AudIoSwitch.Desktop` 通知識別。兩者均獨立於 Portable 設定檔。

`theme` 支援 `system`、`light`、`dark`，高對比優先採用系統色。`animation` 可選 `system` 或 `reduced`。成功 OSD 顯示時間限制為 250–10000 ms。失敗與部分套用仍會顯示。普通使用維持 `retry_startup_devices = false`，實驗行為見 [延後套用](AUDIO.md#初始裝置延後就緒的提案)。

開啟 `debug_logging` 才會在設定旁寫入 `AudIoSwitch.log`。每份上限 512 KiB，輪替時只保留一份 `.log.1`。複製診斷資訊會提供版本、狀態與計數，省略完整 Endpoint ID。

### 資料規則

- `profiles` 陣列依建立順序排列，拖曳會更新陣列。Profile ID 不隨名稱改變。複製時產生新 ID，清除專屬快捷鍵，儲存後加在末尾。
- 沒有選擇就省略 `selected_profile`。若參照的 ID 已失效，回到未選擇狀態，不自動套用第一筆。
- `mode = "endpoint"` 必須指定該方向的完整 ID。線上時讀取 Windows 名稱，離線時顯示 `last_known_name`。`keep_current` 無須 ID。
- 不保存即時 Windows 預設值、裝置可用性、預覽項目或 Pending。下次啟動重新讀取。
- 目前只支援 Schema 1。同版舊檔缺少新增欄位時沿用預設值。未知版本（包括 0 和 99）會拒絕載入，保留原檔。跨版本轉換仍缺少舊版樣本。

## 寫入、搬移與復原

| 情境 | 處理方式 |
| --- | --- |
| 一般儲存 | 在同一目錄寫入暫存檔，確認可解析後以 Atomic Replace 更新，保留上一份有效的 `.bak` |
| 外部變更或唯讀 | 儲存前比對磁碟上的主檔與載入時的內容，外部變更時停止寫入。若主檔或指引唯讀，停止需要改寫該檔的操作 |
| 主檔損毀 | 保留原始資料，提供從有效備份復原或選取其他檔案的選項 |
| 儲存失敗 | 清楚標示本次變更未保存，避免讓使用者以為下次啟動能還原 |
| 更換資料目錄 | 先確認權限與既有檔案，複製並驗證設定及圖示，成功後才更新指引。保留來源資料 |
| 目標已有設定 | 讓使用者選擇使用現有資料或搬入目前資料，避免無提示覆蓋 |
| 切回預設目錄 | 驗證預設目錄的資料後才解除指引 |
| 搬移 EXE | 手動開啟時檢查登入啟動項目是否仍指向舊位置，提供修復 |

**重灌範例**　若只保留了自訂資料目錄，請在新程式中選「載入既有設定」，選取原本的 `AudIoSwitch.toml`。確認差異後，程式會更新指引並重新註冊快捷鍵。若登入啟動項目與目前位置或偏好不符，可在設定中修復。

復原前會保留損毀檔案為 `AudIoSwitch-*.damaged`。復原或從其他位置載入後只讀取音訊，正常重啟仍依保存的選擇執行。

## v1.1 個人化與還原

### 自訂 Profile 情境圖示

在 Profile 編輯器選「情境圖示 → 匯入圖片」。圖片只在本機處理，格式與大小限制同[裝置圖片](#自訂裝置圖片)。預覽滿意後按「儲存」，程式才把縮圖放進資料目錄的 `icons/`，並在該 Profile 的 `icon` 欄位保存相對路徑。取消草稿不會匯入檔案。

例如「會議」和「遊戲」共用同一副耳機，兩者可以各自使用不同圖片。複製 Profile 時會沿用原本的圖示。選「更換圖片」、「恢復預設」或任一內建圖示後儲存，只改變正在編輯的 Profile。其他 Profile、裝置及舊備份仍可使用原圖。移動資料目錄及匯出 ZIP 時會包含已引用的圖片，相同圖片只收錄一次。

### 自訂裝置圖片

在「裝置管理」為指定裝置選擇內建圖示、匯入本機 PNG、JPEG、WebP、ICO 或恢復預設。匯入上限 16 MiB，寬高各不超過 4096 px。程式會檢查檔案內容，保留透明度，等比例縮小至最長邊 256 px，存成 PNG。原圖移除後仍可使用。若圖片遺失或損毀，改用內建圖示，不影響切換。

圖片綁定 Endpoint ID。多個 Profile 共用同一麥克風時只需設定一次。內建代碼有 `speaker`、`headphones`、`microphone` 和 `display`。自訂檔名採用 PNG 內容的 SHA-256，相同圖片只存一次。恢復預設只解除該裝置的綁定，保留檔案供其他裝置與舊備份使用。

### ZIP 備份與還原

Portable 發行 ZIP 含程式與授權文件。要把 Profile 和圖片帶到另一台電腦，請使用程式內的「匯出 ZIP」。更新程式時先從 Tray 結束舊程序，再替換 EXE，保留原本的設定及圖片。

「設定 → 匯出 ZIP」會寫出主檔與引用的 PNG，排除 EXE、指引檔、Log、Cache 和 Windows 登錄項。匯出前先儲存變更。缺少引用圖片時請重新匯入或恢復預設，目的檔已存在時請另取檔名。

```text
ZIP --> Validate TOML + PNGs --> Preview --> Cancel
                                    |
                                 Confirm
                                    v
                      Install images by content
                                    |
                      Backup TOML --> Replace TOML --> Refresh
```

「從 ZIP 還原」先驗證內容，再列出 Profile 數量、相同 ID 的名稱和所選裝置差異。取消不會改寫主檔或備份。確認時若本機主檔已有外部變更，會停止還原。

確認後取代目前設定，保留本機資料目錄和 `start_with_windows`。`start_minimized`、排序、選擇和其他偏好隨備份載入。原主檔有變更時保留為 `.bak`，下次改寫時輪替。圖片先寫入，若後續儲存失敗，可能留下未引用的 PNG。ZIP 未加密，內含裝置 ID 與使用者圖片。

主檔大小上限為 2 MiB，最多 256 張 PNG，每張上限 1 MiB、寬高各 512 px。解壓後合計最多 32 MiB。只接受主檔與引用的 `icons/*.png`，拒絕額外檔案、重複名稱、連結與越界路徑。

### Device Remapping

重灌 Windows 或更換 Driver 後，原 ID 可能無法對應。「裝置管理」依方向列出找不到的端點及受影響的 Profile。已停用或未插入但仍可辨識的端點保留原對應。

重新對應只列出同方向的可用裝置，名稱與描述用於候選排序。確認後一起更新共用該 ID 的 Profile 和裝置圖片。原裝置已恢復、候選已失效或新舊圖片設定衝突時，程式會停止變更。若只是暫時離線，可選擇稍後處理。

ZIP 還原與重新對應都不會立即切換音訊。要立即切換，請確認後按「套用」或「重新套用」。下次正常啟動仍依保存的選擇執行。
