# 程式架構

[文件首頁](../README.md) / [Windows Audio](AUDIO.md) / [設定檔](CONFIGURATION.md) / [測試計畫](TESTING.md)

## 設計目標

GPUI 負責互動與呈現，Windows 整合負責讀寫系統。預覽、確認選擇、套用裝置、回報實際結果是四個不同步驟。分開處理可以避免快速連按時反覆切換，也方便在沒有音訊硬體的環境測試決策。

```text
    GPUI views         Win32 hotkeys / Tray       Startup timers
        |                       |                       |
        +-----------------------+-----------------------+
                                v
                     App state + Profile logic
                         |             |
                   Load / Save     Refresh / Apply
                         |             |
                         v             v
                    TOML files    Audio worker (COM)
                                       |
                              MMDevice / PolicyConfig
                                       |
                      Device events and results --> App state
```

## Rust 模組分工

| 模組 | 責任 |
| --- | --- |
| [main](../src/main.rs)、[platform](../src/platform.rs) | 啟動、Single Instance、視窗喚回、焦點與 `RegisterHotKey` |
| [tray](../src/tray.rs)、[system](../src/system.rs) | `Shell_NotifyIconW`、主視窗訊息、Windows Toast、登入啟動及復原提示 |
| [ui](../src/ui.rs) | GPUI 主視窗、Profile 草稿、[裝置清單](../src/ui/devices.rs)、[裝置管理](../src/ui/management.rs)、設定、[Switcher 與 OSD](../src/ui/overlay.rs) |
| [profile](../src/profile.rs) | 以 Snapshot 比對 Profile、計算方向別的套用決策、建立本輪預覽順序 |
| [worker](../src/worker.rs)、[audio](../src/audio.rs) | 排程、合併要求、[服務訂閱](../src/worker/service.rs)、COM、列舉、裝置事件、寫入與回讀 |
| [config](../src/config.rs) | 選擇與排序、TOML 讀寫、備份與復原、[圖片](../src/config/icons.rs)、[ZIP](../src/config/archive.rs) 與[裝置對應](../src/config/remap.rs) |
| [diagnostics](../src/diagnostics.rs) | 記錄 Apply 決策與回讀結果，限制 Log 大小及輪替 |

## 狀態與事件

| 狀態 | 生命週期 | 更新來源 |
| --- | --- | --- |
| Profiles、Selected Profile、偏好 | 跨啟動 | 使用者編輯、確認選擇或還原 |
| 編輯中的 Profile 與裝置清單 | 本次編輯 | 開啟清單時指定方向，點選後只改草稿，儲存才更新 Profile |
| Audio Snapshot | 執行期間 | 列舉、預設值查詢與寫入後回讀 |
| Switcher 預覽與本輪順序 | 按鍵操作期間 | 開啟、移動、確認或取消 |
| 啟動 Pending | 只在初始化階段 | 指定方向尚未就緒、就緒或取消 |
| 最新套用要求與執行中要求 | 操作期間 | 使用者確認與 Audio worker 回報 |

[Profile 狀態](PRD.md) 由選擇與快照推導，避免多存一份容易過期的「已套用」旗標。

### 從裝置清單到套用

```text
eRender  --> Snapshot[0] --> Output picker --> draft.output
eCapture --> Snapshot[1] --> Input picker  --> draft.input

Draft -- Save --> Profile -- Confirm selection --> Apply --> Read back
```

[裝置清單](UI-UX.md#選擇裝置)以當前方向的 Snapshot 產生。點選時重新檢查清單方向及該方向的 Endpoint ID，避免同名裝置或過期事件改到另一欄。取消清單保留原草稿。儲存已選 Profile 時送出 `Select(generation, None)` 取消舊要求並重新比對，保留 `selected_profile`。

`Config::select` 只更新所選 ID 與最近使用紀錄。`Preview::start` 從已加入 Switcher 的 Profile 建立本輪清單，僅在 MRU 模式排序副本。手動拖曳才透過 `Config::reorder` 移動既有項目。

### 執行緒與切換順序

1. GPUI 主執行緒更新畫面及處理使用者事件。慢速 COM 操作交給能正確初始化與釋放 COM 的 Audio worker。
2. 音訊通知 callback 只送出變更訊號，立即返回。將短時間的重複訊號合併為一次 Refresh。
3. 使用者確認時更新 Selected Profile，安排保存並送出帶序號的 Apply。預覽或取消不會發送 Apply。
4. 同一時間最多一個 Apply 寫入系統。執行中若出現多筆要求，尚未開始的只保留最新一筆。開始前重新確認目標仍有效，依最新快照執行。
5. 舊結果不能覆蓋較新的選擇或顯示過期的成功 OSD。最後回讀 Windows，若最新目標失敗就據實呈現差異。

例如「工作」執行中，依序收到「遊戲、電影、會議」。完成已發出的操作後，直接處理「會議」。若使用者改按取消選擇，清掉還沒開始的套用要求，已寫入的 Windows 設定維持原狀。

## 啟動與結束

- 先判斷 Single Instance。已有程序就喚起其主視窗並退出，避免重複註冊快捷鍵與重新套用。
- 載入資料後建立 Tray、註冊快捷鍵與音訊事件，進入 [初始化流程](AUDIO.md)。主視窗是否顯示取決於啟動方式與偏好。
- 快捷鍵衝突時保留 Tray 和主視窗操作。Explorer 重新啟動後恢復 Tray。音訊服務恢復後重新建立監聽並讀取現況，不視為 APP 重新啟動。
- 收到 `WM_SIZE / SIZE_MINIMIZED` 後，先確認 Tray 圖示可用，再用 `IsIconic` 檢查視窗是否仍然最小化，避免延遲的訊息把已還原的視窗藏起來。Tray 雙擊直接喚回原視窗，保留設定草稿。
- 按 X 時依偏好縮至 Tray 或結束。結束時先同步隱藏主視窗，讓 AccessKit 在 UI 執行緒的 COM 與 Thread Local Storage 仍有效時處理失焦，避免清理期間發生錯誤。

## 技術參考

- [GPUI Windows](https://gpui.rs/docs/platforms/windows/) 與 [GPUI Versioning](https://gpui.rs/docs/reference/versioning/) 涵蓋平台需求及版本相容性。
- [Microsoft RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) 說明系統快捷鍵、重複按鍵與註冊限制。
