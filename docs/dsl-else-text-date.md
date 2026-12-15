# 種子語言補缺口：else 值、等號比較、日期（文字先不進計算格）

> 2026-12-15。對應 John 選的 A：else → 文字 → 日期，和 seed 前 10 項同時進行。

## 1. 這次加了什麼

| 功能 | 寫法 | 說明 |
|---|---|---|
| `if` 當值用 | `let pay = if price >= 100.0 { price * 0.9 } else { price };` | 兩邊各放一個運算式，**一定要有 `else`**；可以接 `else if` |
| 等於 / 不等於 | `w == 6.0`、`n != 0.0` | 在值的位置得到 1.0 / 0.0，跟 `<` 一樣 |
| 日期 | `today()`、`date(2026.0, 12.0, 25.0)`、`year/month/day/weekday(d)` | 日期是「從 1970-01-01 算起第幾天」（當地時間），加減天數直接用 `+ -`，兩天相差用 `b - a` |
| 時間 | `now()`、`time(18.0, 0.0)`、`hour(t)`、`minute(t)`、`minutes_until(a, b)` | 時間是毫秒；`minutes_until` 過了午夜會自動算到隔天 |

日期函式在**解析之後就展開成加減乘除和 `floor`**（`src/stdlib.rs`），所以：

- **不加任何能力**：用到日期的計算格，編出來還是只有 seed 那 6 個 import（sin cos get set ld sd）。
- **計算格還是「同樣輸入、同樣輸出」**：唯一的時鐘是 `now()`，它讀 `ld(4094.0)`，由主程式在每次執行前寫進去（跟 `ld(4095.0)` 的亂數同一招）。
- 曆法用 H. Hinnant 的 `days_from_civil / civil_from_days`，測過前後各 500 多年每 97 天一點都能來回換算。

### 錯誤訊息照樣會指路

```
line 1, col 29: this `if` is used as a value, so it needs an `else`
1 | let p = if 1.0 > 0.0 { 2.0 };
  |                             ^
hint: add the value for the other case: `if a > 100.0 { a * 0.9 } else { a }`
```

```
'date' takes 3 argument(s), got 1
hint: date — date(y, m, d) → day number
```

## 2. 文字：這一版**不**放進計算格（刻意的）

指令要求的字串操作（相接、長度、取一段、取代、大小寫、數字轉文字）這一版沒做，原因：

1. seed 的計算格輸出只有**數字**（`run(x) -> f64`，寫進 32 個 slot / 4096 格）。要讓計算格回傳文字，需要新的記憶體模型（線性記憶體 + UTF-8 緩衝），會動到瀏覽器端與伺服器端的「圍欄」（fence），這是安全邊界，應該單獨審。
2. 實際 App 要的文字，大多是「**把數字顯示成好讀的樣子**」：`2026-12-25`、`星期五`、`還有 00:35`、`NT$ 135`。這交給零件的 `format` 做更安全，也跟小程序「邏輯在 JS、顯示在模板」一樣。
3. 真的需要「改字」的場景（翻譯、摘要）已經有 `ai` 零件。

**建議的下一步（要 John 決定才做）**：在 seed 零件加 `format`：

| format | 輸入 | 顯示 |
|---|---|---|
| `date` | 日數 | `2026-12-25` |
| `md` | 日數 | `12/25` |
| `weekday` | 日數或 0–6 | `星期五` |
| `hhmm` | 分鐘 | `00:35` |
| `clock` | 毫秒 | `17:25` |
| `money` | 數字 | `NT$ 1,350` |

如果之後真的要在計算格裡處理文字，設計方向：字串存在 host 端、計算格只拿「編號」（handle），所有字串函式都是純函式、不能碰網路，跟 `ld/sd` 同一種封閉模式。

## 3. 給 AI 的提示詞（短版規格 + 3 個例子）

```
值的選擇:let v = if 條件 { 值 } else { 值 };  (else 必寫,可接 else if)
比較:< > <= >= == !=  → 1.0 / 0.0
日期 = 第幾天(當地時間):today()、date(y,m,d)、year(d) month(d) day(d)、weekday(d)(0=日…6=六)
時間 = 毫秒:now()、time(h,m)、hour(t)、minute(t)、minutes_until(now(), time(18.0,0.0))
計算格只算數字;要顯示成日期/星期/時:分,用零件的 format(date / weekday / hhmm)
```

例 1 下班倒數（顯示用 `format:"hhmm"`）
```
minutes_until(now(), time(18.0, 0.0))
```

例 2 滿百打九折
```
let price = x;
require price >= 0.0;
let pay = if price >= 100.0 { price * 0.9 } else { price };
ensure result <= price;
pay
```

例 3 週末提醒
```
let w = weekday(today());
if w == 0.0 { 1.0 } else if w == 6.0 { 1.0 } else { 0.0 }
```

## 4. seed 要怎麼接上（這個 PR 合併後）

seed 目前釘在 wasm-jit `b7f4cdd`（`web/pkg/SOURCE.txt`）。步驟：

1. **合併這個 PR**。注意：它的底是 `worktree-ai-native-dsl` 分支（`require/ensure` + 指路錯誤訊息，commit `bade036`、`ce9e18d` 之前沒合進 main），這次一起帶進 main。
2. **seed 伺服器端**：`Cargo.toml` / `Cargo.lock` 的 wasm-jit 改到合併後的 commit，`cargo update -p wasm-jit`。
3. **seed 瀏覽器端**：在 wasm-jit 跑
   `wasm-pack build --target web --release --out-dir <seed>/web/pkg`
   並把 `web/pkg/SOURCE.txt` 改成新 commit（兩邊必須同一版，這是 fence 的規定）。
4. **seed `web/canvas.js`**：每次執行計算格前寫入當地時間（台灣沒有日光節約，+8 小時）：
   ```js
   const NOW = 4094; // ld(4094.0): local epoch ms
   coll[NOW] = Date.now() + 8 * 3600000;
   ```
   要放在 `coll[RAND] = Math.random()` 旁邊（三處：`act`、計時器、首次執行）。
   **繪圖格會先 `coll.fill(0, DRAW_BASE)`，寫入時間要在清空之後**，不然 `now()` 會變 0。
   `4094` 這格目前沒有任何零件使用（繪圖區最多到 4091、亂數是 4095），之後也要保留不給清單用。
5. **提示詞**：加上第 3 節那段，版本號往上加。
6. **零件 `format`**（第 2 節，等 John 決定）。

**舊 App 不受影響**：沒用到新語法的計算格，編出來的 WASM 一位元都不變（只多認得 `==`、`!=`、`if` 值和日期名稱）。唯一的變化：以前叫 `now`、`today`、`date`… 的**使用者自己的函式呼叫**現在會被當成日期函式——但計算格本來就不能定義函式，這些名字以前一律是「沒有這個能力」的編譯錯誤，所以不會有舊 App 壞掉。

## 5. 驗證

- `cargo test --workspace`：全過（wasm-jit lib 50 個測試，新加 9 個：if 值、else-if 鏈、缺 else 的指路訊息、if 分支裡寫 let 的指路訊息、`==`/`!=`、日期換算、1000 年來回性質測試、時鐘、參數個數錯誤）。
- `cargo clippy -p wasm-jit --all-targets -- -D warnings`：0 警告。（workspace 裡 `shengchen` 本來就有 4 個 clippy 錯，不是這次造成的，CI 只跑 test。）
- `wasm-pack build --target web --release`：成功。
- 實際執行：`cargo run --example dsl_dates -- /tmp/dsl && node tools/dsl_dates.mjs /tmp/dsl`，用假時鐘（2026-12-15 17:25）跑 4 個計算格 8 個案例全對：下班倒數 35 分、過 18:00 變 1415 分、滿百打九折、`require` 擋負數、離聖誕節 10 天、星期二不是週末、星期六是週末。
