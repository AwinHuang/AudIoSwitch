# AudIoSwitch 多語言實作計畫

讓常在多組音訊裝置間切換的人，一進入 GitHub 就能看懂 AudIoSwitch 適合哪些情境，下載後也能用熟悉的語言完成第一次切換。

**狀態**　2026-12-28 已實作六語介面與 README，完成本機自動測試及部分 Windows 桌面驗收。技術選型見[多語言指南](../I18N.md)，測試範圍、未測項目與限制見[驗收紀錄](../VALIDATION.md#多語言驗證)。尚未發版。

## 1. 產品方向與範圍

已確認的三項決策

1. GitHub 首頁 [README.md](../../README.md) 使用英文，另提供完整的繁體中文、日文、德文、法文、西班牙文版本。
2. 繁體中文介面將使用者看到的 Profile 稱為「情境」。繁中 README 首次介紹時寫「音訊情境（Profile）」，之後簡稱「情境」。程式碼、設定格式與技術文件保留 `Profile`。
3. README 採簡潔的產品介紹，先說明適用對象與日常情境，再用截圖和實際操作展示切換流程。

首版涵蓋 APP 自有介面、Windows 整合中由 APP 提供的文字、使用者可見錯誤，以及六份完整 README。開發文件維持繁體中文。保留現有音訊切換、快捷鍵、登入啟動及 Portable ZIP 行為。語言資源隨 EXE 發行，可離線使用。

| 語言選單顯示名稱 | Language Tag | Repository 根目錄文件 | 情境的建議譯名 |
|---|---|---|---|
| English | `en` | `README.md` | Profile |
| 繁體中文 | `zh-TW` | `README.zh-TW.md` | 情境 |
| 日本語 | `ja` | `README.ja.md` | プロファイル |
| Deutsch | `de` | `README.de.md` | Profil |
| Français | `fr` | `README.fr.md` | Profil |
| Español | `es` | `README.es.md` | Perfil |

## 2. README 首頁設計

每份文件都從產品名稱、六語導覽、標語與簡短情境描述開始。讓下載連結和 Switcher 截圖緊接正文，避免讀者先捲過安裝或建置細節。以下為文案草案。

### 繁體中文

> **多組音訊裝置，多種使用情境，一鍵切換。**
>
> 工作時用桌面喇叭，開會時換上耳機，玩遊戲時改用獨立麥克風？如果你常在這幾組裝置之間切換，可以把每組 Windows 預設輸出和輸入存成一個音訊情境（Profile）。
>
> 設定快捷鍵後，就能像用 `Alt+Tab` 切換視窗一樣，按住預覽，放開套用。看電影時只想把聲音送到電視，也可以讓麥克風維持原狀。

### English

> **Multiple devices. Different setups. One shortcut.**
>
> Do you switch between desktop speakers for work, a headset for meetings, and a dedicated mic for gaming? AudIoSwitch lets you save each combination of Windows default output and input devices as a profile.
>
> Set up a shortcut, then switch profiles much like switching windows with `Alt+Tab`. Hold to preview and release to apply. Watching a movie? Send audio to your TV and leave your microphone unchanged.

### 六份 README 的共同內容

- [x] 語言導覽使用各語言自稱與相對路徑，標示目前語言。以目前工作樹的 README 為基準，先保留既有編修，再建立英文首頁。
- [x] 首圖用工作、會議、遊戲、電影展示多組裝置，圖說解釋「已套用」與「即將切換」。優先產出各語言的實際介面截圖，使用模擬裝置並標明。共用截圖時註明畫面語言，提供當地語言的 alt text 與圖說。
- [x] 保留 Windows x64 下載與安裝、從原始碼建置、第一次切換、快捷鍵、個人化、常見問題、更新與備份還原、開發與授權。補上切換顯示語言的方法。
- [x] 第一次操作以「工作 → 會議 → 工作」串起建立、複製、儲存、套用與預覽取消。明示快捷鍵預設關閉、儲存情境不會直接套用，以及 Windows 預設通訊裝置與個別 APP 指定裝置的限制。
- [ ] 操作步驟逐項比對同語言 UI。驗證章節 anchor、截圖、下載連結、授權及跨語言導覽。連往繁中技術文件時標註文件語言。檢查 [Release workflow](../../.github/workflows/release.yml) 既有使用說明連結的目的地。

## 3. 語言選擇與設定生命週期

在「設定 → 一般」加入「顯示語言」，首項為「跟隨系統」，其餘使用上表自稱。即使誤選語言，使用者仍能辨認自己的語言。沿用 [General](../../src/config.rs) 與既有儲存流程。

```toml
[general]
language = "auto"
```

```text
Startup / settings saved / config activated
                     |
              general.language
                /          \
       supported tag      auto / missing
             |                  |
             |          Windows UI language
             |                  |
             |         exact -> compatible -> en
              \                /
               effective locale
                      |
           message key + arguments
                      |
             locale -> en -> safe error
```

| 條件 | 建議行為 |
|---|---|
| 初次啟動或舊設定缺欄位 | 以 Serde 預設值採用 `auto`，維持 `schema_version = 1`，不因讀取而重寫設定 |
| 明確指定支援語言 | 優先於 Windows 顯示語言，重開後保留 |
| 跟隨系統 | 使用 Windows 使用者介面語言，忽略大小寫，先比完整 tag，再比相容語言。例如 `de-AT → de`、`fr-CA → fr`、`es-MX → es` |
| 中文變體 | `zh-Hant`、`zh-TW`、`zh-HK`、`zh-MO` 對應繁中。明示 script 時優先採用 script。首版暫定 `zh-Hans`、`zh-CN`、`zh-SG` 及未指明字體的 `zh` 回退英文 |
| 系統語言不支援或查詢失敗 | 使用英文。首版在啟動、切回自動或重新載入設定時重新解析，暫不監聽 Windows 即時語言變更 |
| 設定含未知語言字串 | 顯示英文並保留原值，直到使用者明確改選。不可因此觸發整份設定復原 |
| 設定尚未載入或損壞 | 在 [啟動流程](../../src/main.rs) 先取得系統語言供錯誤與復原對話框使用。載入成功後再套用偏好 |
| 缺少翻譯 | 單一訊息回退英文，記錄缺少的 key。英文也缺漏時顯示可識別的安全提示，不中止 APP |

### 切換語言的時機

1. 在 [settings.rs](../../src/ui/settings.rs) 將語言納入 `prefs`、`unsaved_preferences` 與 `save_settings`。取消、驗證失敗或寫檔失敗時維持原語言。
2. 儲存成功後立即切換。留意 `commit` 已呼叫 `update_tray`，須在刷新 Tray 前同步有效語言。更新 GPUI 主畫面、既有輸入框 placeholder、狀態文字與開啟中的 Switcher，下一次選單與通知也採新語言。已送至 Windows 的歷史通知保持原樣。
3. 在 [storage.rs](../../src/ui/storage.rs) 的 `activate_config` 統一處理切換資料目錄與還原。建議 ZIP 隨設定保留語言，還原前用目前語言預告變更，確認成功後才切換。舊 ZIP 缺欄位時採 `auto`。
4. 單獨切換語言不套用音訊、不改動情境選取與排序、不重設快捷鍵。保留使用者輸入、搜尋內容與裝置綁定。

## 4. 資源與程式設計

### 選型與檔案

先用兩種語言驗證 `rust-i18n`，候選方案為 Fluent。用「儲存」、「無法載入 {path}」與「還原 {count} 張圖片」實測靜態字串、具名參數、複數、執行中切換、並行測試隔離及離線打包。記錄依賴成本、授權與限制後採用能滿足需求的最簡方案。下列目錄以 TOML 示意，實際格式依選型決定。

```text
locales/
  en.toml      zh-TW.toml    ja.toml
  de.toml      fr.toml       es.toml
src/
  i18n.rs      locale resolution and message lookup
docs/
  I18N.md      glossary, resource format and contributor guide
```

- 以英文作為 key 與參數契約的基準。採 `common.save`、`profile.apply`、`restore.image_count` 等穩定語意 key。以完整句子為翻譯單位，讓譯者能調整語序。數量訊息按語言處理複數，測試 0、1、2。
- 讓 locale 可顯式指定，避免平行測試互相改變語言。只在顯示時格式化動態訊息。跨執行緒或長期保存的狀態優先傳遞既有 enum、錯誤種類與參數，避免依賴翻譯後的字串做邏輯判斷。
- 翻譯 APP 提供的錯誤原因與處置建議，保留底層 API 錯誤碼及診斷原文。使用者命名、Windows 裝置名稱、Endpoint ID、檔案路徑、快捷鍵與序列化欄位原樣保留。
- 統一「情境」「維持原狀」「套用」「重新套用」等操作與狀態。保留 AudIoSwitch 與 Switcher 名稱。既有使用者資料即使含有 Profile 字樣也不可批次取代。

### 逐區盤點與移植

| 工作區 | 檔案 | 重點 |
|---|---|---|
| 主畫面與編輯器 | `src/ui.rs`、`src/ui/{settings,management,devices}.rs` | 導覽、按鈕、欄位提示、搜尋、驗證、空白與離線狀態 |
| 快速切換 | `src/ui/overlay.rs`、`src/tray.rs` | Switcher、OSD、Tray 選單、Tooltip、長名稱截斷 |
| 設定與備份 | `src/ui/storage.rs`、`src/config.rs`、`src/config/*.rs` | 匯入、還原摘要、覆寫確認、圖片與裝置重新對應、診斷摘要 |
| Windows 整合 | `src/main.rs`、`src/platform.rs`、`src/system.rs` | 啟動失敗、復原選項、檔案對話框標題、Toast XML 跳脫。原生按鈕由 Windows 決定語言 |
| 其餘錯誤來源 | `src/audio.rs`、`src/profile.rs`、`src/worker*`、`src/diagnostics.rs` | 沿錯誤傳遞路徑檢查最終呈現，區分使用者提示與技術 Log |

## 5. 實作順序與交付條件

| 階段 | 工作 | 進入下一階段的條件 |
|---|---|---|
| 1. 基準 | 盤點既有文字與測試，建立術語表、繁中與英文首頁草稿 | 每一類文字有對應畫面或觸發流程，記錄既有測試結果 |
| 2. 基礎架構 | 完成選型、資源嵌入、語言解析、設定讀寫與切換 | 英文與繁中可來回切換，舊設定可用，失敗不改語言 |
| 3. 雙語移植 | 依工作區逐批移植並補測試，先涵蓋建立情境到套用的完整流程 | 兩語均能完成主要操作、復原與錯誤流程，無遺漏的 APP 固定文字 |
| 4. 擴充四語 | 翻譯日、德、法、西文，校對術語與複數，調整版面 | 六語通過資源檢查及桌面操作驗收 |
| 5. 文件 | 完成六份 README、截圖、語言導覽與 `docs/I18N.md`，同步 [設定說明](../CONFIGURATION.md) 與 [操作說明](../UI-UX.md) | 六份文件皆能依畫面完成首次切換，連結有效 |
| 6. 發版 | 整合 CI，驗證 Release EXE 與 Portable ZIP，記錄 [驗收結果](../VALIDATION.md) | 記錄實測環境、未測項目與限制，確認可離線切換六語 |

## 6. 測試與驗收

### 自動化

- [x] 將六語 key、空值、重複定義、資源解析與具名參數一致性納入 `cargo test`。直接讀取各語言資源檢查，避免 fallback 掩蓋缺漏。複數分支依語言規則檢查。讓既有 Release workflow 執行相同檢查。
- [x] 測試明確選擇優先、地區與 script 比對、未知語言、Windows 查詢失敗、單一 key fallback，以及兩個 locale 同時格式化訊息。
- [x] 測試舊版 TOML 與 ZIP、儲存重開、取消、寫入失敗、還原與資料目錄切換。比對未知欄位、名稱、ID、排序、快捷鍵與音訊寫入次數。
- [x] 盤點 [desktop_tests.rs](../../src/ui/desktop_tests.rs)、[overlay.rs](../../src/ui/overlay.rs)、[v11.rs](../../tests/v11.rs) 等直接斷言中文的案例。保留既有斷言，優先透過明確測試語言維持可重現性。若需修改既有測試，先列出原因與影響並取得同意。
- [ ] 檢查六份 README 的語言導覽、對應章節、相對路徑與圖片。人工核對 GitHub 呈現、各語言 anchor 與操作名稱。

依 [測試指南](../TESTING.md) 在 Windows 執行，每批功能修改後先跑相關 unit test，整合後執行完整檢查。依賴變更時一併更新並審查 `Cargo.lock`。

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked
cargo build --release --locked --bin AudIoSwitch
```

### Windows 桌面與文件驗收

| 項目 | 操作與通過條件 |
|---|---|
| 首次使用 | 六語分別依 README 建立工作與會議情境，預覽、取消、套用、切回。術語與畫面一致 |
| 即時切換 | 逐一另存六語再切回自動，確認主畫面、設定、輸入提示、Tray、Switcher、通知與錯誤訊息。重開後語言正確 |
| 版面 | 六語檢查 960×760 與最小 640×480，涵蓋明暗主題及 100%、125%、150%、200% DPI。長文字可換行或調整寬度，重要操作可見可按，日文與繁中無缺字 |
| 異常狀態 | 模擬離線、快捷鍵衝突、設定損壞、備份無效與無法寫入。復原提示要能對照 Windows 實際按鈕，特殊字元不破壞通知 |
| 可攜性 | 在乾淨目錄離線啟動 Release EXE，無外部語言檔仍可切換六語。再測 ZIP 搬移、升級及舊設定還原 |
| 翻譯品質 | 逐語檢查語意、自然度、複數、快捷鍵與操作結果。記錄人工校閱狀態，未經母語校閱者明示限制 |

互動測試使用隔離設定及模擬裝置。依 [測試指南](../TESTING.md) 個別執行 GPUI 案例，不整批執行 `--ignored`。分開記錄自動測試、桌面驗收與實體音訊測試結果。

## 7. 後續維護

新增或變更使用者可見功能時，同一批變更同步六語資源、對應 README 步驟及受影響的截圖。將新增語言方式、術語選擇、複數範例、檢查指令及例外處理整理至後續建立的 `docs/I18N.md`。若某語言驗收失敗，記錄重現步驟與影響範圍，修正後重測再宣告支援。
