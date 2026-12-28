# 測試、除錯與驗收

[文件首頁](../README.md) / [產品需求](PRD.md) / [Windows Audio](AUDIO.md) / [程式架構](ARCHITECTURE.md) / [開發順序](ROADMAP.md)

第一版要驗證選對裝置、快速切換，以及保留使用者在 Windows 做的變更。逐項進度見 [TODO](../TODO.md)，各版結果見 [v1.0 與 v1.1 驗證紀錄](VALIDATION.md) 和 [v0.1 Prototype 驗證紀錄](PROTOTYPE.md)。預設測試不切換裝置、不播放、不收音，硬體測試需個別啟用。

| 目的 | 從這裡開始 |
| --- | --- |
| 驗證選擇、排序或排程 | [Unit Test](#unit-test) |
| 逐項驗收 [TODO](../TODO.md) | [v1.0 驗收案例](#v10-驗收案例) |
| 驗證圖片、還原與重新對應 | [v1.1 功能驗收](#v11-功能驗收) |
| 第一次在實機測試 | [實機測試前準備](#實機測試前準備) → [驗證一次完整切換](#驗證一次完整切換) |
| 已經遇到問題 | [除錯流程](#除錯流程) → [記錄與還原](#記錄與還原) |
| 版本驗收 | [Windows Integration Test 與手動驗收](#windows-integration-test-與手動驗收) · [效能量測](#效能量測) |

## Unit Test

在 Repository 根目錄執行 `cargo test --locked`，核對案例名稱與執行數量。`0 tests` 表示沒有執行任何測試。純邏輯使用模擬裝置快照與可控制的時間，無須啟用麥克風或等待 600 秒。

| 測項 | 預期結果 |
| --- | --- |
| 空選擇、相同組合、多個 Profile 共用裝置 | 不自動配對，保留明確選擇 |
| Output 與 Input 的可用、離線、符合、不同、Keep Current | 逐方向決定是否寫入。離線優先顯示，仍列出另一方向的差異 |
| 儲存、編輯、取消選擇、刪除所選項目 | 不產生額外 Apply，記住的 ID 正確更新 |
| Fixed Order、MRU、反向循環、0 或 1 個項目 | 納入離線項目，排除未加入項目，取消不變更順序 |
| 連按、取消、舊回報晚到 | 只保留最新待執行要求，不顯示舊成功提示 |
| 啟動時序 | 0、10、30、60、120、300、600 秒各檢查一次。之後停止啟動排程，繼續接收事件，查詢或服務訂閱失敗時仍須重試 |
| 延後套用提案 | 僅待就緒方向補套用一次，超時或外部變更後不再寫入 |
| TOML 讀寫、相對路徑、損毀與版本轉換 | 保存後可讀回，資料夾搬移後可用，錯誤不覆蓋有效檔案 |

## v1.0 驗收案例

每個代碼可獨立重測。先跑純邏輯與暫存目錄案例，再跑 Windows 互動。將「實作完成」、「自動測試通過」、「實機通過」分開記錄。未執行要寫原因。每輪結果依[記錄與還原](#記錄與還原)保存。

### 多語言驗證

預設測試包含語言解析、原始 TOML 資源契約、舊版設定與 ZIP、README 路徑及介面用詞。另在互動式 Windows 桌面逐一執行下列案例，保持測試視窗焦點。

```powershell
cargo test --release --locked --bin AudIoSwitch gpui_language_switch -- --ignored --test-threads=1
cargo test --release --locked --bin AudIoSwitch gpui_first_switch_in_six_languages -- --ignored --test-threads=1
```

第一項在 640×480 使用雙向維持原狀，檢查語言草稿、儲存失敗、切換、搜尋值與 Switcher 卡片。第二項在 960×760 使用模擬裝置，將套用請求導到測試 channel，逐語檢查建立、複製、選取裝置、預覽取消和來回套用。兩項皆使用暫存目錄。另見[翻譯維護](I18N.md)及[驗收限制](VALIDATION.md)。

### 執行順序

```text
cargo test --locked
   |
   +-- Simulated snapshot / time     A01-A03, P01-P04, U01, N02
   +-- Temporary directory           C01-C06, D03
   |
   v
Release EXE --> Empty folder --> Tray / UI / restart --> 600 s + samples
   |
   +-- Isolated Windows account --> Login / recovery / notifications
   +-- Audio test setup ---------> Role readback --> Streams --> Restore
```

先執行以下命令。最後兩項使用 Windows Audio 服務，僅讀取，不開啟串流。避免直接執行所有 `--ignored` 測試，因為其中有變更預設裝置、播放及收音的案例。

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo test --locked --lib enumerate_windows_audio -- --ignored
cargo test --locked --bin AudIoSwitch windows_resume_reopens_monitor_without_applying -- --ignored
```

| 需要定位的案例 | 可單獨執行的測試 | 仍需另外驗證 |
| --- | --- | --- |
| A01、A03 | `cargo test --locked --bin AudIoSwitch worker::tests` | 模擬的 deadline、重試及方向判斷無法代替真正的睡眠、服務重啟或裝置晚到 |
| A02、P01–P03、U01 | `cargo test --locked --test profiles` 與 `cargo test --locked --test v1` | 實際視窗的舊回報、拖曳、搜尋、焦點與輸入事件 |
| P03 · 裝置清單 | `cargo test --release --locked --bin AudIoSwitch gpui_device_picker -- --ignored --test-threads=1` | 隔離的 GPUI 編輯器驗證同名選取、方向隔離、取消及未儲存草稿。實體裝置拔插另測 |
| C01–C06、P04、L01–L03、U02–U04 | `cargo test --locked --test v1`、`cargo test --locked --bin AudIoSwitch windows_login` | 檔案選擇器、權限、登入註冊、實際圖示與主題。登入測試僅驗證命令列路徑 |
| N02、D03 | `cargo test --locked --bin AudIoSwitch reminders_only`、`cargo test --locked --bin AudIoSwitch log_rotation` | Windows 通知中心、勿擾與實際寫檔錯誤 |
| R02 · Tray | 啟動獨立的 App 後執行 `cargo test --locked --bin AudIoSwitch explorer_reports_tray_icon -- --ignored --nocapture` | 非空矩形只證明 Explorer 找得到圖示。另測單擊、雙擊、右鍵及 Explorer 重啟 |
| R02 · 最小化 | `cargo test --release --locked --bin AudIoSwitch gpui_minimize_settings_to_tray_and_restore_draft -- --ignored --test-threads=1` | 以 Windows 最小化命令驗證視窗隱藏、Explorer 圖示與還原後的設定草稿。另測實體雙擊及 Tray 無法建立時的工作列入口 |

**GPUI 整合測試**　先結束 AudIoSwitch，於可互動的 Windows 桌面單獨執行以下命令。測試在暫存目錄建立四個雙向 Keep Current 的 Profile，開啟真實視窗，依序呼叫編輯器、設定、預覽、取消與套用流程，再模擬失敗、恢復及過期回報。檢查儲存後重讀的內容、Log、診斷文字與關閉成功 OSD 的效果。這項測試使用程式內部事件，仍需另測實際滑鼠、快捷鍵與 DPI。

```powershell
cargo test --locked --bin AudIoSwitch gpui_profile_settings_and_preview -- --ignored --test-threads=1
```

**記錄範例**　`P02 | Release 版本或雜湊 | Windows build / DPI | 預期 B,C,A | 實際 B,C,A | 選擇與 MRU 不變 | 拖曳已測，重開待測`。若在測試期間更新 EXE，分開記錄舊版與新版結果。

**共用起點**　在獨立目錄放 Release EXE，保留原設定不動。準備兩個不同 ID 的同名 Output、一個 Input、一個離線 ID。先用模擬 Snapshot 和可控制的時間。UI 測試可用兩方向皆 Keep Current 的 Profile，另以 [A 至 D](#驗證一次完整切換) 驗證實際寫入。每次操作前後記錄選擇、MRU、Apply 次數與各方向寫入次數。啟動項目與服務測試用可復原的測試帳號或 VM。

### 音訊狀態與時序

| ID | 準備與操作 | 通過條件 |
| --- | --- | --- |
| A01 | 在第 601 秒模擬查詢失敗兩次再恢復，無使用者輸入。另測喚醒、服務重啟及恢復後改預設裝置 | 錯誤期間保留上次快照並標未確認。可自行重新註冊、讀到後續事件。健康時無週期工作，整段沒有 Apply |
| A02 | 讓 Output 寫入失敗、Input 成功，再從 Windows 手動使兩者符合。另送出舊序號成功、最新序號回讀失敗 | 首次顯示逐向結果，手動修正後回到 Applied。舊序號不觸發成功 OSD，最新讀取失敗仍保留選擇並顯示無法確認 |
| A03 | 僅在提案測試中讓啟動離線方向分別於 59、60、61、90 秒就緒。重跑時在第 20 秒改預設、改選、編輯、刪除或取消 | 僅原本未就緒且預設未被改動的方向可在期限內補寫一次。已符合、超時、取消、讀取失敗、來源不明都不補寫。未啟用時全部為零次 |

### Profile 與鍵盤操作

| ID | 準備與操作 | 通過條件 |
| --- | --- | --- |
| P01 | 選定有專屬快捷鍵、離線裝置及 Keep Current 的 Profile。複製後先取消，再複製並儲存、重開 | 取消不留資料。副本 ID 唯一，快捷鍵空白，保留圖示、兩方向與參與狀態。選擇與 MRU 不變，複製過程零 Apply |
| P02 | 依 B、A、C 建立，選 A 再重開，驗證正反循環。將首項拖至末項、末項拖回中間、原地放下及拖出清單取消。重開後分別預覽 Fixed Order 與 MRU | 預設順序仍為 B、A、C，從 A 前進到 C、反向到 B。拖曳後 TOML 陣列與畫面一致，不改選擇、不套用。MRU 只調整 Switcher，排除項不參與 |
| P03 | 分別按輸出、輸入的「選擇裝置」，直接點選或選「維持原狀」。測試進階搜尋、部分 ID、大小寫、同名、無結果及離線裝置。用鍵盤與滑鼠查看及複製完整 ID。重新命名後拔除並重開 | 清單直接列出對應方向，選取只更新該方向的草稿。取消保留原值，重新開啟清除篩選。完整 ID 與方向正確。所有共用 Profile 保留最新名稱，不改綁同名裝置 |
| P04 | 選圖示後取消，再儲存、複製及重開。載入未知圖示 | 取消保留原值，儲存後清單與預覽一致，未知圖示有預設顯示 |
| U01 | 用 0、1、3、4、7、20 項測快按、長按、Shift、四向鍵、滾輪、點選及 Esc。最後一列只留一項 | 全部可到達，垂直移動依欄位，焦點可見，Esc 後放開零 Apply，Enter 後放開僅一次。重測排除及離線項 |
| U02 | 以兩種成功提示時間各測三次，再關閉提示。重測單向離線、雙向離線與回讀失敗 | 成功依設定消失，記錄首幀至消失時間與偏差。關閉只抑制成功提示，例外仍說明成功及未完成方向，不搶焦點 |
| U03 | 依序切換 Light、Dark、System，重開並在執行中切換 Windows 主題 | 固定主題不跟隨系統。System 隨系統變化，檢查輸入框、主視窗、Switcher、OSD 的背景與文字 |
| U04 | 開啟 Windows 高對比，切換減少動畫，鍵盤巡覽並觸發離線與失敗 | 系統色可讀、焦點可見，無須顏色即可辨識狀態。停用動畫不改長按判斷與 OSD 計時 |

### Portable 與啟動

每案使用不同暫存目錄。先記錄主檔、備份、指引與目標檔案的原始內容，失敗及取消後逐一比對。檔案操作不得觸發 Apply。

| ID | 準備與操作 | 通過條件 |
| --- | --- | --- |
| C01 | 瀏覽含空白及中文的子目錄、開啟位置、搬移整棵目錄、從不同工作目錄啟動，再切回預設 | 相對 EXE 解析，開啟正確目錄。驗證預設資料後才解除指引 |
| C02 | 載入另一份含不同選擇、失效 ID、衝突快捷鍵的設定。分別取消與確認 | 取消保留原檔與註冊。確認後顯示差異，失效選擇清空，衝突可修正，只有明確套用才寫音訊 |
| C03 | 依序測空目標、有檔案時取消、使用目標、搬入來源。再讓目標或指引唯讀，於複製中途製造失敗 | 不靜默覆蓋。成功才切換位置，保留來源與原目標備份。失敗可從舊指引重啟，無部分資料被採用 |
| C04 | 破壞主檔，分別提供有效、損毀、過新及缺失的備份。先取消再嘗試復原 | 有效備份可讀回並保留損毀檔。無有效來源時可另選或退出，禁止覆蓋過新主檔 |
| C05 | 拔除自訂磁碟或移走主檔，測取消、接回重試、另選目錄、回預設。另測無權寫指引 | 提示實際路徑及保存失敗。決定前不改指引、不建立空設定、不套用舊副本 |
| C06 | 載入省略新增欄位的 v1、未知 0、過新 99 與不合法 TOML。取得真實舊版樣本後另測轉換兩次與中斷 | v1 補預設且保留未知區段，未知版本原樣保留。已知舊版轉換前有有效備份，重跑不重複轉換 |
| L01 | 先記錄測試帳號啟動項。開啟登入啟動，登出登入，再停用重登。另測無權寫入 | 預設關閉，開啟時只啟動一次，停用後不啟動。寫入失敗顯示偏好與實際差異，結束後還原原項 |
| L02 | 登入時隱藏開與關各一次，另手動啟動、重複啟動、模擬 Tray 建立失敗 | 僅登入且勾選時隱藏，無 Tray 時可操作。第二次只喚回主視窗，不重複套用 |
| L03 | 啟用後將 EXE 搬至含空白路徑，手動開啟，先拒絕再確認修復 | 拒絕保留原值，確認才更新正確引用的路徑與登入參數。重登只執行新位置一次 |

### 通知、診斷與發行

| ID | 準備與操作 | 通過條件 |
| --- | --- | --- |
| N01 | 已選時在 Windows 變更 Output，點 Toast。再於改選或刪除後點舊通知 | 顯示外部差異，可開啟 App。過期通知絕不套用舊 Profile。通知不可用時仍可從 Tray 與主視窗查閱 |
| N02 | 短時間送 20 次相同事件，再 Refresh、解除差異、重現一次。分別測未選、自己套用、勿擾、關閉兩類提醒 | 同一段持續差異最多一次，恢復後再發生可再提醒。未選、自己套用不提醒。尊重 Windows 勿擾，偏好分別生效 |
| D01 | 比對 About、Cargo 版本、Windows build 及目前設定位置，切換目錄後重看 | 顯示實際執行版本與使用路徑，無過期資訊 |
| D02 | 分別在未選、離線、讀取失敗時複製至純文字編輯器 | 可辨識版本、狀態與錯誤，無錄音或完整 Endpoint ID，複製不變更設定 |
| D03 | 預設啟動後檢查目錄。開啟 Log，連續切換至超過容量上限，再關閉。另測唯讀目錄 | 停用無新增寫入。可依序號追蹤方向、決策、失敗與回讀，總量有界，失敗不阻塞切換 |
| R01 | 依[效能量測](#效能量測)分開測冷啟動與常駐，關窗後等超過 600 秒再取至少 60 秒樣本 | 記錄取樣起訖、CPU time 差、Working Set、GPU 與各段延遲。無法量到的欄位標未測，記憶體僅記錄觀察值，其餘超出目標列待查 |
| R02 | 逐列執行 [Windows 驗收](#windows-integration-test-與手動驗收)與[實際串流](#驗證實際使用的串流)，每個環境獨立記錄 | 每列有結果、基準、限制及還原確認。區分回讀與聲學結果，不把單一 build 外推到其他環境 |
| R03 | 將待發行 ZIP 解壓至全新目錄，以一般帳號離線開啟、儲存、搬移、重開、退出 | 不含私人設定、Log 或測試資料，不需安裝。版本與 ZIP 一致，移動後資料完整，退出釋放快捷鍵 |

### 本輪補充驗證

在獨立目錄執行 `cargo test --locked --test recovery` 可重測 C02、C03、C06 的過期參照、唯讀主檔及指引、外部修改與未知區段。D03 可執行 `cargo test --locked --bin AudIoSwitch diagnostics::`。額外的 Windows 測試請單獨執行。

```powershell
cargo test --release --locked --bin AudIoSwitch windows_service_subscription -- --ignored
cargo test --release --locked --bin AudIoSwitch windows_hotkey_conflict_release_and_dispatch -- --ignored --nocapture
cargo test --release --locked --bin AudIoSwitch gpui_osd_timing_and_exception -- --ignored --test-threads=1 --nocapture
cargo test --release --locked --test portable -- --ignored
```

- 服務測試真正訂閱 Windows Audio，再模擬 callback。服務本身未重啟。
- 快捷鍵測試會短暫註冊 `Ctrl+Alt+9` 及反向組合。放開修飾鍵再測。訊息只送給測試的 Hotkey thread，測得時間截至預覽佇列。
- OSD 測試使用雙向 Keep Current，各測三次 500、1000 ms，再關閉成功提示並模擬回讀失敗。每 10 ms 檢查 GPUI 視窗 handle，與實際螢幕出現、消失時間可能有差異。
- Portable 測試將 Release EXE 複製到獨立的中文路徑，先用 `--login` 隱藏啟動，再以隱藏的第二個程序喚回主視窗。確認原程序持有視窗、正常關閉且設定未變。執行前先關閉常駐程式。

## v1.1 功能驗收

先執行 `cargo test --locked --test v11`。關閉常駐程式後，再執行 `cargo test --release --locked --bin AudIoSwitch gpui_restore_and_device_management -- --ignored --test-threads=1`。此案例在隔離目錄確認還原後可讀取圖片，顯示找不到的裝置，取消預覽後選擇及備份仍在。各版對話框的實測範圍見[操作驗證](VALIDATION.md#操作驗證)。

| 案例 | 操作 | 通過條件 |
| --- | --- | --- |
| 圖片 | 匯入 PNG、JPEG、WebP、ICO，刪除原圖、重開、共用圖片後解除其中一個綁定，再移走 PNG | 比例與透明度保留，Input / Output 和情境圖示可區分，缺圖時仍可使用 |
| 匯出 | 加入未引用圖檔、Log、EXE 和指引，匯出後列出 ZIP 內容，再用同名路徑重試 | 僅有主檔及引用的圖片，同名檔案不被覆寫 |
| 還原 | 在另一資料目錄預覽、取消、確認，再試缺圖、重複名稱、路徑越界、過大及未知 Schema 的 ZIP | 取消與驗證失敗不改原設定。確認後仍用本機目錄與登入偏好，保留舊主檔，不送出 Apply |
| 重新對應 | 兩個 Profile 共用消失的 ID，另有同名及不同方向裝置。先延後、重新連線，再測確認與圖示衝突 | 不自動綁定，只列同向可用候選。確認後一次更新共用引用和圖片，選擇、MRU、另一方向不變 |

### Profile 圖片驗收

1. 執行 `cargo test --locked --test profile_images`，確認 Profile 單獨引用、與裝置共用、搬移、ZIP 還原及路徑驗證。
2. 執行 `cargo test --locked --bin AudIoSwitch gpui_profile_image_picker -- --ignored --nocapture`，在 Windows 對話框選擇測試圖片。測試使用暫存目錄，確認取消、預覽、儲存、重讀、開啟 Switcher 與恢復預設，兩個音訊方向均維持原狀。

## 切換介面驗收

使用隔離資料目錄，以[設計基準](DESIGN-SYSTEM.md)比較同一組四張卡片。先用模擬裝置或雙向「維持原狀」驗證，另依 U01–U04 驗收實機。

| 代碼 | 操作 | 預期 |
| --- | --- | --- |
| S01 | 工作已套用，預覽會議，再切到共用耳機的遊戲 | 已套用與焦點可同時辨識，兩列對齊，移動時不重排，Esc 後選擇不變 |
| S02 | 使用長名稱、缺少名稱的 ID、離線麥克風與外部變更，再模擬讀取失敗 | 沒有原始 ID 或錯誤的成功標記，離線原因可見，卡片高度一致 |
| S03 | 以 1、4、5、7、20 筆在小螢幕、混合 DPI、全螢幕下操作 | 方向鍵與畫面欄數一致，焦點始終可見，首尾能循環，關閉後焦點回到原視窗 |
| S04 | 切換明暗、透明效果、高對比與減少動畫 | 對照桌布檢查底板、卡片與文字，停用透明仍可讀，無動畫也有焦點。檢查 OSD、編輯器、設定與裝置管理 |

執行 `cargo test --locked --release --bin AudIoSwitch gpui_card_preview -- --ignored --nocapture` 可在互動式 Windows 桌面重現四卡預覽。測試在暫存目錄建立模擬資料，自動切換程式內的明暗主題、模擬離線與讀取失敗，最後取消預覽。執行期間請保留測試視窗焦點。這個測試不會修改 Windows 主題或預設音訊裝置。

## 實機測試前準備

1. **保存原值**　啟動 App 前記錄 Output、Input 各自的 `eConsole`、`eMultimedia`、`eCommunications`，共六個位置。保存完整 Endpoint ID、裝置狀態、音量、靜音和個別程式指定。查詢失敗與沒有預設裝置應分開記錄。
2. **確認收放音**　確認裝置已開機、連線，麥克風已插妥且解除靜音。依下表固定播放與收音端點，每次只讓一個輸出播放。若某條路徑失敗，只暫停依賴它的聲學驗證。Windows 回讀仍可獨立測試。
3. **建立 Windows 基準**　關閉 App，先從工作列切換輸出，再從音效設定切換輸入。每次只改一個方向，重讀六個位置，記下哪些 Role 連動，以及既有串流是否跟隨。回到相同起點再測 App，不預設兩個一般 Role 一定同步。

| 驗證目的 | 固定播放 | 固定收音 | 判讀重點 |
| --- | --- | --- | --- |
| 建立共同對照 | EDIFIER M60 | Comica_EJoy Uni Pro RX | 同時確認 M60 loopback 與實際收音 |
| 驗證另一支麥克風 | M60 | MeetUp | 保留 Comica 當對照，確認聲源正常 |
| 驗證其他輸出 | G733、MeetUp 分別播放 | Comica | 耳機無人佩戴，將耳罩朝向收音端 |

優先使用現有音量。App 本身不控制音量。經同意暫調音量時，測試工具須先保存原值，並在結束、取消或發生錯誤時[還原並回讀](#記錄與還原)。[G733 麥克風](#g733-麥克風手動驗收)留到程式完成後由使用者手動驗收，不阻擋日常測試。

### 低音量測試範例

- **播放**　先留 2.4 秒量背景。每組雙頻播放 160 ms、間隔 80 ms，每 1.8 秒開始一輪，共三輪。頻率組合依序為 `750+1600`、`1250+1900`、`1000+2300`、`750+1900`、`1000+1600`、`1250+2300` Hz。
- **辨識**　以 48 kHz 取樣，用 120 ms 的 Hann window 每 10 ms 做一次 FFT，找出整段序列共同的時間偏移。各頻率取背景第 90 百分位數與同輪未播放該頻率時的中位數，採較高者為參考。
- **判讀**　每組兩個頻率都比各自的參考值高至少 10 dB 才算命中。每輪至少命中 5 組，三輪至少通過兩輪，且背景不能單獨通過。這是測試環境的初步判準。若中途出現全零樣本或有人調整裝置，待狀態穩定後重測，分開記錄各次結果。

如果 loopback 有訊號，麥克風也有波形，但雙頻辨識不穩，可改用 matched filter。每輪播放一秒不同的已知多頻波形，將原始波形與錄音做 cross-correlation。檢查三輪是否都出現明顯峰值、時間偏移是否一致，並用播放前的背景做負對照。若麥克風整段樣本都是零，先查收音路徑，避免持續增加音量。

## 驗證一次完整切換

用獨立測試設定建立下列 Profile。裝置名稱只供閱讀，實際比對一律使用完整 Endpoint ID。缺少某個裝置時，將相依案例列為未測，避免自動改綁同名裝置。

| Profile | Output | Input | 用途 |
| --- | --- | --- | --- |
| A 桌面 | M60 | Comica | 每組案例的起點 |
| B 耳機 | G733 | Keep Current | 只切 Output |
| C 收音 | Keep Current | MeetUp | 只切 Input |
| D 會議 | G733 | MeetUp | 同時切換兩個方向 |

執行下表每個案例前，先套用 A，確認實際起點是 M60 與 Comica。記錄 App 的操作，另用 Windows 查詢結果交叉確認。每次確認只送出一次 Apply，一次 Apply 可包含多個方向的寫入。

| 操作 | Windows 預期結果 | App 預期結果 |
| --- | --- | --- |
| 按住快捷鍵預覽 D，按 Esc，再放開修飾鍵 | 六個位置不變 | 仍選 A，無 Apply，MRU 不變 |
| 確認 B | G733 / Comica | 只寫 Output，Input 略過 |
| 確認 C | M60 / MeetUp | 只寫 Input，Output 略過 |
| 預覽 D，放開修飾鍵確認，再重新套用 D | G733 / MeetUp | 首次回讀符合後顯示 `Applied`，第二次兩方向都略過寫入 |
| 確認 D，手動把輸出改回 M60 | M60 / MeetUp | 仍選 D，顯示 `OutOfSync`。按「重新套用」才改回 G733 |

每次都檢查通訊 Role 和個別程式指定。若有變動，先比對原生操作和裝置事件，再查 App 寫入紀錄。App 不得主動寫入 `eCommunications` 或個別程式路由。

### 驗證實際使用的串流

**測 Output**　固定 Comica 收音，切換後由測試程式新開「系統預設輸出」播放。核對實際開啟的 Endpoint ID，再比對目標與舊輸出的 WASAPI loopback。只有目標應出現本輪測試序列。最後確認 Comica 也收到。直接指定 G733 播放只能驗證硬體路徑。

**測 Input**　固定 M60 播放，切換後新開「系統預設輸入」錄音。先核對實際開啟的 Endpoint ID，再辨識訊號。Comica 和 MeetUp 可能同時收到 M60，單靠頻率無法區分兩支麥克風。

**測既有串流**　另開一輪，讓 Chrome 在切換前就透過系統預設輸出播放，並保留一個固定輸出的程式當對照。若只有既有串流留在原處，重做相同的 Windows 原生操作。分別記錄新串流、既有串流及固定路由的行為，不強制重啟程式。

## 除錯流程

一次只重現一個問題。記下起始 Profile、操作步驟、預期與實際結果，從下圖找出第一個與預期不符的步驟。Output 與 Input 分開判讀。

```text
Preview -- Esc --> Cancel                   (no Apply)
   |
Confirm --> Selected Profile --> Apply #N
                                   |
                        +----------+----------+
                        v                     v
                     Output                 Input
                        |                     |
                   Write / Skip          Write / Skip
                        |                     |
                        +----------+----------+
                                   v
                     Windows defaults by Role
                                   |
                      +------------+------------+
                      v                         v
               New default stream        Existing stream
                      |                         |
               Endpoint + signal         App behavior
```

| 觀察結果 | 下一步 |
| --- | --- |
| 預覽就切換、按 Esc 仍套用 | 比對預覽、Selected Profile 和 Apply 序號，先用 [Unit Test](#unit-test) 重現 |
| 確認一次卻發出兩筆 Apply | 檢查 Enter、放開修飾鍵和取消事件是否重複處理 |
| 寫入回報成功，回讀 ID 卻不同 | 查方向、寫入目標、Role、HRESULT、裝置狀態和同時發生的外部變更。回讀失敗時顯示無法確認，不報成功 |
| 一個方向離線，另一個方向成功 | 保留成功方向。離線方向不選替代品，顯示 `Unavailable` 和逐項結果 |
| 舊要求晚到，畫面顯示舊 Profile | 對照 Apply 序號、最新待執行要求和 OSD。舊結果不得覆蓋新選擇 |
| 預設值正確，新串流 ID 錯誤 | 查測試程式使用的 Role、個別路由和是否重用了舊串流 |
| 只有 Chrome 仍在舊喇叭播放 | [比較新舊串流](#驗證實際使用的串流)，記錄 Windows 原生操作能否移轉既有串流 |
| 目標 loopback 正確，麥克風沒有命中 | 回到固定端點對照，檢查電源、靜音、擺位和錄音樣本。僅此結果不足以判定切換失敗 |
| 手動選擇被改回 | 查最後一次寫入的來源、啟動套用、Pending 和裝置事件。一般 Refresh 只讀。啟動延後套用仍是[待驗證提案](AUDIO.md#初始裝置延後就緒的提案) |

### 耳機沒有聲音的排查範例

從 A 切到 B。若 Windows 回讀和新串流都是 G733，G733 的 loopback 也有本輪序列，但 Comica 沒收到，先用 M60 確認 Comica 能收音，再直接指定 G733 播放。同樣失敗時記錄「預設輸出切換通過，耳機實際發聲未確認」。保留兩項結論，排查期間不要重複寫入 Windows。

## 記錄與還原

建議 Debug Log 按需開啟並限制大小。用同一個 Apply 序號串起確認、分方向決策、寫入與回讀。保留事件的相對時間，將「確認到回讀」和「確認到收到訊號」分開量測。錄音只在記憶體分析，報告使用裝置代稱，完整 ID 留在本機比對。

```text
版本 / Windows build / 案例 / 起始狀態
操作時間 / 來源 / Apply 序號 / Profile
方向 / Role / 原值 / 目標 / 寫入或略過原因 / HRESULT / 回讀
新串流 ID / 舊串流行為 / loopback / 麥克風命中輪數
預期 / 實際 / 通過、失敗或未測原因 / 還原回讀 / 待查項目
```

1. 正常結束、取消或發生錯誤時，先停止播放與錄音，結束測試用 App，避免排程再次寫入。
2. 還原本輪暫調的音量和測試改動的預設裝置，再核對六個位置、音量與靜音。若使用者中途另做選擇，保留新選擇。無法確認來源、裝置離線或還原失敗時，列出未還原項目，避免盲目覆寫。
3. 修正後先重跑最小重現案例，再反向切回 A，確認未改動的方向和通訊設定仍正確。其餘案例依 [Windows Integration Test 與手動驗收](#windows-integration-test-與手動驗收) 執行。

## Windows Integration Test 與手動驗收

| 情境 | 預期行為 |
| --- | --- |
| 首次啟動、建立 Profile 尚未選取 | 不改 Windows，也不發差異通知 |
| 上次已選，關閉前手動改過裝置 | 下次啟動依最後選擇套用，已符合的方向不重寫 |
| 兩個方向分別離線、同時離線或寫入途中拔除 | 可選擇，保留成功方向，明示未完成的項目，不選替代裝置 |
| 接上同名裝置、重新命名、停用或重新連線 | 按 ID 更新名稱與可用性，不因同名誤綁 |
| 第 20 秒手動切換，第 90 秒耳機上線，第 600 秒後插入 USB 麥克風 | 排程不覆蓋手動變更，停止排程後仍收到裝置事件 |
| 快速按放、按住連按、方向鍵、滑鼠、Enter、Esc | 預覽不切換，確認只執行一次，焦點回到原視窗 |
| 快捷鍵被占用、不同 DPI、多螢幕、全螢幕遊戲 | 衝突可修正，Tray 仍可操作，記錄 Overlay 可見性與焦點限制 |
| 短時間大量事件、勿擾模式 | 同一差異不連續提醒，狀態仍可查看 |
| 睡眠喚醒、Audio Service 或 Explorer 重啟 | 更新實際狀態、恢復監聽與 Tray，不擅自套用 |
| 在設定頁修改選項後最小化，再雙擊 Tray 圖示 | 工作列按鈕消失，原視窗恢復且草稿保留。關閉政策設為結束程式時也應相同 |
| 重複啟動、關閉主視窗、從 Tray 結束 | 維持單一程序，結束後釋放快捷鍵 |
| 搬移 EXE、資料目錄離線、目標已有檔案或唯讀 | 可辨認錯誤並復原，不默默建立空設定或覆蓋既有資料 |
| v1.1 自訂圖片、ZIP 還原與 ID 改變 | 移除原圖仍能顯示，確認重新對應後所有共用 Profile 一起更新 |

### G733 麥克風手動驗收

程式完成後由使用者手動檢查。先在 Windows 直接選取 G733 麥克風並說話，確認輸入音量表有反應。再切回 Comica，以只改 Input 的測試 Profile 選取 G733。確認 Windows 預設輸入、重新開啟的錄音程式與實際說話收音一致，Output 保持原值。最後切回原設定並記錄結果。手動完成前標為「待驗收」。

## 效能量測

使用 Release build，記錄 Windows 版本、硬體、DPI 與測試裝置。將冷啟動、常駐後第一次操作和反覆操作分開量測。以下為設計目標，需經 Prototype 校準。Working Set 的 50 MB 只供觀察，超過時記錄量測條件與趨勢，不單獨作為發行門檻。

| 指標 | 量測方式與目標 |
| --- | --- |
| 快捷鍵處理 | 收到按鍵到更新預覽或排入套用，目標低於 50 ms |
| Overlay | 決定顯示至第一幀，目標低於 100 ms，另列長按判斷時間 |
| 音訊切換 | 分別量測確認至發出要求、Windows 回讀與實際聽見聲音的時間 |
| 常駐資源 | 最後一次排程後關閉主視窗，觀察 CPU 接近 0%、記憶體工作集以低於 50 MB 為初步目標，另記錄 GPU 占用 |

每筆結果需能追溯到測試版本、情境、預期、實際結果和剩餘風險。正式運作前優先修正誤切裝置、覆蓋使用者選擇、資料遺失與錯誤回報成功等問題。
