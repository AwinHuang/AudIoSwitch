# Windows Audio 整合

[文件首頁](../README.md) / [產品需求](PRD.md) / [程式架構](ARCHITECTURE.md) / [驗收案例](TESTING.md)

## 操作基準

**v0.1 觀察**　Windows 11 build 26300 的音效設定與 Prototype 都會同步更新兩個一般 Role。本版每個需切換的方向只寫一次 `eConsole`，再回讀兩個一般 Role。若回讀不同，呈現差異，不追加通訊 Role 寫入。工作列選擇器與其他 build 仍待驗證。詳見 [實測對照](PROTOTYPE.md)。

以 Windows 11 工作列的「選取音效輸出」和 Windows 音效設定的一般預設輸入為對照。Prototype 先量測原生操作前後的 Role，再決定需要寫入哪些 Role。特別檢查使用者已另外指定的通訊裝置。

| 項目 | 實作方向 |
| --- | --- |
| 喇叭與麥克風 | 分別列舉 `eRender` 與 `eCapture` |
| 一般預設裝置 | 讀取 `eConsole`、`eMultimedia`，依原生操作的量測結果處理兩者連動 |
| 預設通訊裝置 | 不主動寫入 `eCommunications`，不以它判定 Profile 差異 |
| 個別程式 | 不修改 Volume Mixer 的個別路由或程式內部設定 |

**待驗證的主要風險**是設定預設裝置。MMDevice API 可列舉、查詢與接收通知。候選寫入方式 `IPolicyConfig::SetDefaultEndpoint` 使用未正式公開的 COM 介面，Windows 更新後可能變動。將呼叫集中在 Windows Audio 模組，保留錯誤資訊，並以回讀結果確認。若目標平台無法可靠切換，明確回報限制。

## 列舉與辨識

透過 `IMMDeviceEnumerator` 取得 Audio Endpoint。保留線上、已停用、未插入與不存在等差異，搭配 Profile 保存的最後已知資訊，避免裝置暫時消失時遺失設定。

| 來源 | 用途 |
| --- | --- |
| `IMMDevice::GetId` | 保存完整 ID，以原值比對，不解析格式或靠名稱識別 |
| `PKEY_Device_FriendlyName` | Windows 顯示名稱，裝置重新命名時更新 |
| `PKEY_Device_DeviceDesc`、`PKEY_DeviceInterface_FriendlyName` | 同名裝置的輔助描述 |
| `IMMDevice::GetState` | 判斷可用性，僅嘗試套用 Active 的正確方向裝置 |
| `GetDefaultAudioEndpoint` | 讀取各方向當前的預設值，允許系統沒有預設裝置 |

同一台會議設備的播放與錄音端點可能共用 Friendly Name，甚至兩者名稱都含「麥克風」。[裝置清單](UI-UX.md#選擇裝置)以列舉時的 `eRender` 或 `eCapture` 決定方向，名稱與描述只協助辨認。選取時在同方向的快照中核對完整 ID。

區分「查詢失敗」與「確定沒有裝置」。發生查詢錯誤時保留上次讀取結果並標示尚未確認。重灌後找不到 ID 的處理見 [Device Remapping](CONFIGURATION.md#device-remapping)。

## Refresh 與 Apply

```text
Device events / startup checks --> Refresh --> Snapshot --> Compare --> UI
                                                ^
Confirmed choice --> Apply --> Write changes --> Read back
```

1. **Refresh** 取得裝置清單、名稱與目前預設值，重新計算差異。手動按「重新讀取」只查詢音訊，不觸發啟動補套用。名稱有變更時可更新設定中的最後已知名稱。背景事件與排程取得相同快照時略過重複回報。
2. **Apply** 先保留使用者確認的選擇，再檢查每個方向。略過 Keep Current、已符合與不可用的方向。沒有可用裝置時不選替代品。
3. 逐項寫入後回讀。若一邊成功，另一邊離線或寫入失敗，保留成功的結果，逐項回報原因。不要把部分成功顯示為完整成功。
4. 確認狀態時使用最新快照。自己的寫入也可能觸發通知，合併同一批變更後再比對，避免把中間狀態誤報為外部修改。

## 啟動檢查與一般監聽

啟動時先註冊 `IMMNotificationClient`，再取得初始快照。所有排程時間以該次程序啟動為起點，單位為秒。

```text
0       10    30    60      120          300           600
|-------|-----|-----|-------|------------|-------------|
Init    R     R     R       R            R             R
Events =====================================================>
```

- **0 秒**　有 Selected Profile 才執行啟動套用。沒有選擇時只列舉與顯示。
- **10、30、60、120、300、600 秒**　R 表示完整 Refresh。排程本身不寫入預設裝置。
- **全程**　監聽 `OnDeviceAdded`、`OnDeviceRemoved`、`OnDeviceStateChanged`、`OnDefaultDeviceChanged`、`OnPropertyValueChanged`。合併短時間內重複事件。睡眠喚醒後讀取現況，不視為重新啟動。
- **600 秒後**　停止啟動排程，仍接收事件。600 秒是檢查上限，無法保證所有裝置已連線。

Worker 透過 [SubscribeServiceChangeNotifications](https://learn.microsoft.com/en-us/windows/win32/services/subscribeservicechangenotifications) 獨立監聽 Windows Audio 服務。收到狀態變更或睡眠喚醒事件就取消 Pending，重建 MMDevice 監聽並讀取現況。結束時先[取消訂閱](https://learn.microsoft.com/en-us/windows/win32/services/unsubscribeservicechangenotifications)，等待 callback 結束再釋放資料。

快照查詢失敗時釋放失效的監聽。查詢失敗或服務訂閱尚未建立時，以 1、2、4、8、16、32 秒的間隔重試，之後每次最多等 32 秒。若啟動檢查更早到期就提前讀取。恢復正常後停止重試。

### 初始裝置延後就緒的提案

**預設關閉，待實機驗收。** 開發版可在 `[general]` 設定 `retry_startup_devices = true` 測試，重開後生效。只在啟動時針對原本不可用的指定方向記錄 Pending。前 60 秒內，背景事件或排程取得的新快照若顯示裝置已可用，且期間沒有外部變更，允許針對該方向補套用一次。已符合就直接結束等待。讀取失敗、睡眠喚醒或服務狀態變更時，取消等待。

- 新選擇、重新套用、取消選擇、編輯或刪除所選 Profile 時，取消舊的 Pending。
- 若某方向的預設裝置發生無法歸因於本次寫入的變更，取消該方向的 Pending。事件本身未必能證明是誰改動，應優先保留 Windows 現況。
- 60 秒檢查後全部清除。例：耳機在第 90 秒連上，只更新狀態與「重新套用」，第 120 秒也不會再切換。

## 使用者可能遇到的限制

例如 Chrome 播放一般影音時通常跟隨預設輸出，網站也可以明確指定輸出。部分已開啟的 Audio Stream 可能需要程式自行重新連線。驗收分開記錄 Windows 預設值與應用程式的播放結果，不強制重啟或改寫應用程式。

## 技術參考

- Microsoft Learn 的 [Device Roles](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-roles) 與 [Default Audio Endpoint Selection](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/default-audio-endpoint-selection) 說明 Windows 如何選擇裝置。
- [Device Properties](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-properties)、[Endpoint ID Strings](https://learn.microsoft.com/en-us/windows/win32/coreaudio/endpoint-id-strings) 與 [Device Events](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-events) 涵蓋名稱、識別與通知。
- [FxSound 的 PolicyConfig 實作](https://github.com/fxsound2/fxsound-app/blob/main/audiopassthru/include/PolicyConfig.h) 可供 Prototype 比對，沒有 Microsoft 公開 API 的相容性承諾。
- [Automatic Stream Routing](https://learn.microsoft.com/en-us/windows/win32/coreaudio/automatic-stream-routing) 與 [Chrome 的輸出裝置選擇](https://developer.chrome.com/blog/audiocontext-setsinkid) 說明應用程式端的行為差異。
