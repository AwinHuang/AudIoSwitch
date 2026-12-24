# v0.1 Prototype 驗證紀錄

[文件首頁](../README.md) / [開發順序](ROADMAP.md) / [測試計畫](TESTING.md)

2026-12-24 在 Windows 11 Pro build 26300 測試。使用 x86_64 MSVC、Rust 1.100.1、GPUI 0.3.0、windows 0.62.2。CPU 為 i7-13700，系統有 RTX 4070 Ti SUPER 與 Intel UHD 770。只驗證這台電腦上的行為。

## v0.1.1 系統匣、命名與快捷鍵

使用獨立的 Portable 目錄驗證 Release 版，未播放或錄音。以下為本輪結果。

| 操作 | 結果 |
| --- | --- |
| 建立「工作室 🎧」，再改為「影音剪輯」 | 名稱可保存並重新載入，ID 與選擇不變 |
| 錄製專屬 `Ctrl+Alt+7` 和全域 `Ctrl+Alt+Y` | 兩組可觸發。嘗試將全域改成相同的專屬組合時收到錯誤，舊組合仍可用 |
| 分別清除兩種快捷鍵並儲存 | 全域和專屬設定可分別移除，名稱保留 |
| 關閉主視窗與重新執行 | 預設程序常駐，Explorer 回報圖示位置，再次執行可喚回原視窗。改為「結束程式」後關窗可退出 |

在 AudIoSwitch 執行期間，執行下列測試可透過 `Shell_NotifyIconGetRect` 檢查圖示是否有非空矩形。這項檢查無法區分圖示是否收在工作列的隱藏區。尚未實際點擊圖示、驗證右鍵選單或重新啟動 Explorer。

```powershell
cargo test --locked --bin AudIoSwitch explorer_reports_tray_icon -- --ignored --nocapture
```

## v0.1.0 音訊與效能結論

一般 Output 和 Input 可獨立切換，也可同時切換。已另行指定的兩個通訊裝置均保留。M60、G733 搭配 Comica 的新串流通過雙頻驗證。涉及 MeetUp 的實際收放音未達門檻。

```text
RegisterHotKey -> Preview -- Esc / blur --> Cancel
                     |
                 Confirm -> Selected ID + MRU -> TOML
                     |
                     v
               Audio worker -> Read -> Plan -> Write -> Read back
                     ^                                     |
MMDevice events -----+                                     v
Startup checks ------+                               GPUI / OSD
```

## 六個 Role 的對照

起點為 G733 和 Comica，輸出及輸入的通訊裝置都已個別指定為 MeetUp。使用 Windows「設定 → 系統 → 音效」各切換一個方向，每次還原後再往下測。原生工作列浮出選擇器未能獨立定址，仍需單獨驗證。

| 操作 | Output Console / Multimedia | Input Console / Multimedia | Communications 輸出 / 輸入 |
| --- | --- | --- | --- |
| 起點與結束 | G733 / G733 | Comica / Comica | MeetUp / MeetUp |
| Windows 選 M60 | M60 / M60 | Comica / Comica | MeetUp / MeetUp |
| Windows 選 MeetUp 麥克風 | G733 / G733 | MeetUp / MeetUp | MeetUp / MeetUp |
| App 套用 A | M60 / M60 | Comica / Comica | MeetUp / MeetUp |
| A → B，只改輸出 | G733 / G733 | Comica / Comica | MeetUp / MeetUp |
| A → C，只改輸入 | M60 / M60 | MeetUp / MeetUp | MeetUp / MeetUp |
| A → D，兩端皆改 | G733 / G733 | MeetUp / MeetUp | MeetUp / MeetUp |
| D → D，兩端略過 | G733 / G733 | MeetUp / MeetUp | MeetUp / MeetUp |
| D → 缺失輸出與 Comica | G733 / G733 | Comica / Comica | MeetUp / MeetUp |

- Rust 測試使用完整 ID 比對，測試設定與主程式分離。A 至 D 由相同的 Audio 模組執行，收到 MMDevice 事件。缺失方向使用不存在的測試 ID，寫入錯誤與回讀失敗另用模擬測試。
- GPUI 另以兩個只指定輸出的 Profile 快按 `Ctrl+Alt+J`，G733 → M60 → G733。每步以獨立的 pycaw 查詢核對六個 Role。測後比對原始六個 ID 和 10 個 Active Endpoint 的音量、靜音，全數相符。兩個顯示器端點曾暫時消失，恢復後已重新核對。
- 寫入只呼叫一次 `IPolicyConfig::SetDefaultEndpoint(eConsole)`。這是未公開介面，[ABI 參考](https://github.com/fxsound2/fxsound-app/blob/main/audiopassthru/include/PolicyConfig.h)與 [MMDevice 預設查詢](https://learn.microsoft.com/en-us/windows/win32/api/mmdeviceapi/nf-mmdeviceapi-immdeviceenumerator-getdefaultaudioendpoint)分開驗證。程式不寫入個別路由，這次未以已指定路由的程式交叉驗證。

## WASAPI 與實際聲音

依 [低音量測試](TESTING.md#低音量測試範例)使用 48 kHz、三輪各六組雙頻。每輪至少 5 組、至少兩輪達標，且背景不得通過。雙頻各自的峰值為 0.06，MeetUp 播放另將測試樣本乘以 0.125。沒有調整 Windows 音量。錄音只在 RAM 分析。

| 串流 | 播放 / 收音 | 目標 loopback | 麥克風 | 結果 |
| --- | --- | --- | --- | --- |
| 固定 | M60 / Comica | 6、6、6 | 6、6、6 | 通過 |
| 固定 | G733 / Comica | 6、6、6 | 5、4、5 | 通過 |
| 固定 | M60 / MeetUp | 6、6、6 | 2、3、3 | 收音未確認 |
| 固定 | MeetUp / Comica | 6、6、6 | 2、0、0 | 喇叭實際發聲未確認 |
| 新開預設 | M60 / Comica | 6、6、6 | 6、6、6 | 通過 |
| 新開預設 | G733 / Comica | 6、6、6 | 5、6、6 | 通過 |
| 新開預設 | M60 / MeetUp | 6、6、6 | 2、1、1 | 收音未確認 |

所有案例的另一個輸出 loopback 均未命中，背景未通過。新串流 ID 正確。包含 MeetUp 的聲學測試回傳失敗，仍執行還原。需再確認擺位、收音處理與環境噪音，可依測試計畫另做 matched filter 對照。G733 麥克風保留給使用者手動驗收。

## UI 與效能

- 已實測首次啟動、建立後未選取、快按、Shift 反向、MRU、離線 OSD、預覽失焦取消、取消選擇、重啟保留選擇、第二個程序喚起原視窗及正常結束。預覽失焦後設定檔內容不變。
- Release 首次以「預覽」開啟 Switcher 到 GPUI frame callback 為 19.6 ms，未包含長按判斷時間，也未量到螢幕實際呈現。按「檢視 Role」可查看最近一次數值。最終一輪 Release 測試由呼叫 Apply 至回讀，單向切換約 26–32 ms，雙向 37.5 ms，已符合時 21.8 ms。
- 主視窗開啟、3 個 Profile，約 15 秒內 CPU time 增加 93.75 ms，Working Set 約 62.5 MiB。GPU Engine 取樣合計 0%，專用記憶體約 64.3 MiB。此數值高於初步 50 MB 目標，尚無關窗常駐模式，未執行 600 秒後的正式量測。
- 自動操作工具會先啟用主視窗，無法隔離長按修飾鍵、方向鍵、Enter、Esc、滾輪與 Overlay 點選。取消後放開、確認兩次及反向循環已用模擬事件測試。跨程式焦點、混合 DPI、多螢幕、全螢幕、Chrome 既有串流、服務重啟與實體拔除未測。

## 重現方式

在 Repository 根目錄執行一般測試。預設略過四個實機入口，包含前述系統匣測試。

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo test --locked --lib enumerate_windows_audio -- --ignored --nocapture
```

最後一項只列舉，不開啟收音。另兩個入口需要實機同意，請避開會議。先依 [測前準備](TESTING.md#實機測試前準備)記錄原值，確認 G733 無人佩戴。結束 App，以免啟動套用或並行操作干擾結果。

1. 在目前 PowerShell session 設定 `AUDIO_TEST_M60`、`AUDIO_TEST_G733` 為輸出 ID，`AUDIO_TEST_COMICA`、`AUDIO_TEST_MEETUP` 為輸入 ID。新版編輯器可搜尋裝置並按「複製 ID」。測 MeetUp 喇叭另設 `AUDIO_TEST_MEETUP_OUT`。
2. `switch_and_restore` 要求起始一般裝置為 G733 / Comica，兩個一般 Role 需一致。執行期間暫時變更 Windows 預設。結束或回傳錯誤時，僅在目前值與測試預期一致時還原該方向。強制終止程序無法保證還原，須另行核對。
3. `fixed_paths` 直接播放並收音。將 `PROBE_OUTPUT` 設為 `M60`、`G733` 或 `MEETUP_OUT`，`PROBE_INPUT` 設為 `COMICA` 或 `MEETUP`。可設 `AUDIO_TEST_QUIET=1` 把測試樣本振幅降至八分之一。
4. 只有在要驗證新開的預設串流時，才額外設定 `AUDIO_TEST_ACOUSTIC=1`，再執行 `switch_and_restore`。該模式也會播放與收音。

```powershell
cargo test --release --locked --test windows_audio switch_and_restore -- --ignored --nocapture
cargo test --release --locked --test windows_audio fixed_paths -- --ignored --nocapture
```

## 當時仍在規劃

本頁描述早期 Prototype。當時排程只做 Refresh，完整編輯器、Toast、登入啟動、設定搬移與復原、主題仍在規劃。後續實作見 [TODO](../TODO.md)。
