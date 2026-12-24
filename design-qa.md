# Switcher 視覺驗證

本次驗證以四張卡片的辨識、排列和狀態為主。使用 Windows 11 build 26300、175% 縮放，資料來自[隔離的 GPUI 測試](src/ui/overlay_test.rs)。未變更 Windows 預設音訊裝置。

![同寬比對，上方為定案圖，下方為 GPUI 實機截圖](docs/assets/design/switcher-compare.png)

## 比對條件

| 項目 | 實測內容 |
| --- | --- |
| [定案圖](docs/assets/design/switcher-reference.png) | 1672 × 941 px。以左上座標 (59, 258) 擷取 1560 × 444 px 底板，等比例縮至約 1372 × 391 px |
| [實機截圖](docs/assets/design/switcher-light.png) | GPUI client area 784 × 220 邏輯像素，1372 × 385 實體像素。原生視窗以 Windows DPI 換算，無 CSS viewport |
| 狀態 | 工作已套用、會議預覽中，遊戲與會議共用 G733，電影的輸入維持原狀 |
| 比對範圍 | 完整底板、四卡比例、工作右上角、會議焦點框與兩列裝置。實測底板後方是程式主視窗，原圖為彩色桌布 |

## 比對結果

- **尺寸與留白**　實機卡寬 308 px，原圖同寬換算約 306 px。外側留白約 38 px，卡片間距約 21 px。外框在卡片外繪製，切換到遊戲後各卡片仍在原位。
- **文字與圖示**　標題為 21 px Bold，裝置為 14 px Medium，使用 Segoe UI 與 Windows 中文 fallback。檢視四個標題及英數裝置名稱，沒有錯字、重疊或換行。立體圖示採透明 PNG，方向與勾號採 Tabler SVG。
- **色彩與狀態**　底板透出後方色彩，卡面維持實色。工作卡的勾號與會議的 Teal 外框可同時辨認。[離線案例](docs/assets/design/switcher-offline.png)中，「未插入」與「離線」均保留在裝置名稱之前，長標題顯示省略號。
- **P3**　重新製作的手把比定案圖略小，中文字重與喇叭線條也略有差異。未發現妨礙辨識或操作的差異。

## 修正紀錄

1. **P2，深色卡片與底板過於接近**　降低底板亮度並在卡片內加細邊，補償內距。[重測畫面](docs/assets/design/switcher-dark.png)可辨識四張卡的邊界、第三張的焦點與第一張的差異文字。
2. **P2，主視窗的快速切換操作被推到首屏下方**　將操作列移出捲動區並統一套用按鈕寬度。[寬視窗](docs/assets/design/profiles.png) 1505 × 1243 px 與[窄視窗](docs/assets/design/profiles-compact.png) 1128 × 856 px 均可見完整操作列。窄版導覽改在上方。

## 驗證邊界

已驗證模擬預覽、切換焦點、裝置狀態變更與取消。此結論涵蓋上述視覺比對。混合 DPI、全螢幕遊戲、真實快捷鍵釋放、系統高對比與透明偏好切換待依[測試計畫](docs/TESTING.md#切換介面驗收)另行實測。

final result: passed
