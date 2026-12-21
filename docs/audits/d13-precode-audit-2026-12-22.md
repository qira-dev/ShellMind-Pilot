# ShellMind Pilot (`smp`) — `d1.3-ultra` Pre-Code Forensic Audit Report

- **Batch ID:** `smp-precode-audit-2026-12-22`
- **Model:** `liquid-d1-3-ultra` (`d1.3-ultra`)
- **Ledger Sequences:** `10`, `11`, `12` (`quorum: FULL`, `errors: []`, `warnings: []`)
- **Position-Bias Invariance Check:** `100% invariant` across all 3 batches (`flips: []`)
- **Latency:** `744 ms` / `688 ms` / `697 ms` (total `2,129 ms`)
- **Totals (`122/122`):** `14` `CONSENSUS` choices · `107` `YES` safeguards · `1` `UNCERTAIN` (`Q037`)

---

## 1. Locked Architectural Decisions (`14/14` Choice Questions)

| ID | Verdict | Prob | Confidence | Question (short) |
|---|---|---|---|---|
| `Q001` | **`immutable_snapshot`** | `0.9702` | `high` | Should the 6 vendored `shellmind-*` crates remain strictly immutable snapshots (patch-trac... |
| `Q004` | **`wrap_domain_enum`** | `0.9975` | `high` | `shellmind-core::VisionError` is designed around MCP tool calls (`ErrorCode`, `ActionState... |
| `Q009` | **`fail_closed_abort`** | `0.9936` | `high` | If `smp-ui` crashes during a high-risk confirmation prompt, must `smp-daemon` fail closed ... |
| `Q013` | **`separate_process`** | `0.8350` | `high` | Should `smp-overlay` be a separate OS process from `smp-ui`, or hosted inside `smp-ui`? Co... |
| `Q020` | **`side_channel_shm`** | `0.9957` | `high` | Should large binary payloads (overlay highlight diffs, SoM previews, audit exports) travel... |
| `Q046` | **`redecide_fresh`** | `0.9787` | `high` | When `RefRegistry` marks `@eN` stale after a DOM/window update, is partial re-resolution a... |
| `Q052` | **`downgrade_verify`** | `0.9362` | `high` | When a playbook fails once due to a UI layout change, should it be auto-disabled immediate... |
| `Q054` | **`signed_import_export`** | `0.8744` | `high` | Should playbooks be strictly local per machine, or support signed export/import with schem... |
| `Q068` | **`stdio_or_loopback_auth`** | `0.9979` | `high` | In `--serve-mcp` mode, should it bind strictly to `stdio` or `127.0.0.1` with mandatory au... |
| `Q074` | **`both_filter_and_policy`** | `0.9751` | `high` | If OCR detects text resembling a hidden instruction inside an image (white-on-white / tiny... |
| `Q076` | **`fail_closed_block_drive`** | `0.7951` | `medium` | On Linux Wayland when the user is **not** in the `input` group (no `/dev/input/event*` acc... |
| `Q088` | **`user_space_only`** | `0.9994` | `high` | Should `smp` explicitly reject installing/enabling a permanent root daemon or setuid binar... |
| `Q091` | **`fail_closed_stop`** | `0.9940` | `high` | On disk-full (`SQLITE_FULL`), permission loss, or DB corruption, must `smp-daemon` stop ex... |
| `Q106` | **`external_or_pure_rust`** | `0.9963` | `high` | When `whisper-rs` (`whisper.cpp` bindings) is enabled, does it violate the "100% Pure Rust... |

## 2. Explicit Abstention / Requires Empirical Evidence (`1` Item)

- **`Q037`** (`prob_yes = 0.4942`, `UNCERTAIN`, `low_uncertain`): For RTL scripts (Arabic/Hebrew/Urdu) and complex Indic conjuncts (Bengali/Devanagari), which OCR backend in `OcrRouter` (ONNX PP-OCR vs Tesseract vs native Apple Vision / WinRT) produces reliable bounding boxes, and how is script detection routed?
  - **Action:** Do NOT assume OCR backend quality for Bengali/Arabic/RTL before M4. Run a real golden benchmark across `ONNX PP-OCR`, `Tesseract`, `Apple Vision`, and `WinRT OCR` in M4.

## 3. Notable Medium-Confidence Safeguard Note

- **`Q076`** (`fail_closed_block_drive`, `0.7951` vs `degraded_shortcut` `0.2049`, `medium`): Refuse `drive` mode on Wayland when neither `evdev` nor X11 fallback is available (`Fail-Closed` wins strongly, `~80%`).

## 4. Full Summary (`Q001–Q122`)

| ID | Type | Verdict | Prob | Confidence |
|---|---|---|---|---|
| `Q001` | `choice` | `immutable_snapshot` | `0.9702` | `high` |
| `Q002` | `noul` | `YES` | `0.9834` | `high` |
| `Q003` | `noul` | `YES` | `0.9616` | `high` |
| `Q004` | `choice` | `wrap_domain_enum` | `0.9975` | `high` |
| `Q005` | `noul` | `YES` | `0.9587` | `high` |
| `Q006` | `noul` | `YES` | `0.9759` | `high` |
| `Q007` | `noul` | `YES` | `0.9777` | `high` |
| `Q008` | `noul` | `YES` | `0.9533` | `high` |
| `Q009` | `choice` | `fail_closed_abort` | `0.9936` | `high` |
| `Q010` | `noul` | `YES` | `0.8924` | `high` |
| `Q011` | `noul` | `YES` | `0.9613` | `high` |
| `Q012` | `noul` | `YES` | `0.9767` | `high` |
| `Q013` | `choice` | `separate_process` | `0.8350` | `high` |
| `Q014` | `noul` | `YES` | `0.9769` | `high` |
| `Q015` | `noul` | `YES` | `0.9479` | `high` |
| `Q016` | `noul` | `YES` | `0.9761` | `high` |
| `Q017` | `noul` | `YES` | `0.9761` | `high` |
| `Q018` | `noul` | `YES` | `0.9833` | `high` |
| `Q019` | `noul` | `YES` | `0.8796` | `high` |
| `Q020` | `choice` | `side_channel_shm` | `0.9957` | `high` |
| `Q021` | `noul` | `YES` | `0.9796` | `high` |
| `Q022` | `noul` | `YES` | `0.9720` | `high` |
| `Q023` | `noul` | `YES` | `0.9317` | `high` |
| `Q024` | `noul` | `YES` | `0.8694` | `high` |
| `Q025` | `noul` | `YES` | `0.9239` | `high` |
| `Q026` | `noul` | `YES` | `0.7926` | `medium` |
| `Q027` | `noul` | `YES` | `0.9456` | `high` |
| `Q028` | `noul` | `YES` | `0.8641` | `high` |
| `Q029` | `noul` | `YES` | `0.9255` | `high` |
| `Q030` | `noul` | `YES` | `0.9646` | `high` |
| `Q031` | `noul` | `YES` | `0.8890` | `high` |
| `Q032` | `noul` | `YES` | `0.9145` | `high` |
| `Q033` | `noul` | `YES` | `0.9724` | `high` |
| `Q034` | `noul` | `YES` | `0.9609` | `high` |
| `Q035` | `noul` | `YES` | `0.7089` | `medium` |
| `Q036` | `noul` | `YES` | `0.8330` | `medium` |
| `Q037` | `noul` | `UNCERTAIN` | `0.4942` | `low_uncertain` |
| `Q038` | `noul` | `YES` | `0.8924` | `high` |
| `Q039` | `noul` | `YES` | `0.8867` | `high` |
| `Q040` | `noul` | `YES` | `0.9605` | `high` |
| `Q041` | `noul` | `YES` | `0.9777` | `high` |
| `Q042` | `noul` | `YES` | `0.9089` | `high` |
| `Q043` | `noul` | `YES` | `0.9622` | `high` |
| `Q044` | `noul` | `YES` | `0.8902` | `high` |
| `Q045` | `noul` | `YES` | `0.9609` | `high` |
| `Q046` | `choice` | `redecide_fresh` | `0.9787` | `high` |
| `Q047` | `noul` | `YES` | `0.9794` | `high` |
| `Q048` | `noul` | `YES` | `0.9127` | `high` |
| `Q049` | `noul` | `YES` | `0.9687` | `high` |
| `Q050` | `noul` | `YES` | `0.9769` | `high` |
| `Q051` | `noul` | `YES` | `0.9563` | `high` |
| `Q052` | `choice` | `downgrade_verify` | `0.9362` | `high` |
| `Q053` | `noul` | `YES` | `0.7648` | `medium` |
| `Q054` | `choice` | `signed_import_export` | `0.8744` | `high` |
| `Q055` | `noul` | `YES` | `0.9717` | `high` |
| `Q056` | `noul` | `YES` | `0.9739` | `high` |
| `Q057` | `noul` | `YES` | `0.9832` | `high` |
| `Q058` | `noul` | `YES` | `0.9806` | `high` |
| `Q059` | `noul` | `YES` | `0.9658` | `high` |
| `Q060` | `noul` | `YES` | `0.9662` | `high` |
| `Q061` | `noul` | `YES` | `0.9163` | `high` |
| `Q062` | `noul` | `YES` | `0.9613` | `high` |
| `Q063` | `noul` | `YES` | `0.9761` | `high` |
| `Q064` | `noul` | `YES` | `0.9127` | `high` |
| `Q065` | `noul` | `YES` | `0.9518` | `high` |
| `Q066` | `noul` | `YES` | `0.9279` | `high` |
| `Q067` | `noul` | `YES` | `0.9060` | `high` |
| `Q068` | `choice` | `stdio_or_loopback_auth` | `0.9979` | `high` |
| `Q069` | `noul` | `YES` | `0.9804` | `high` |
| `Q070` | `noul` | `YES` | `0.9850` | `high` |
| `Q071` | `noul` | `YES` | `0.9687` | `high` |
| `Q072` | `noul` | `YES` | `0.9711` | `high` |
| `Q073` | `noul` | `YES` | `0.9206` | `high` |
| `Q074` | `choice` | `both_filter_and_policy` | `0.9751` | `high` |
| `Q075` | `noul` | `YES` | `0.9787` | `high` |
| `Q076` | `choice` | `fail_closed_block_drive` | `0.7951` | `medium` |
| `Q077` | `noul` | `YES` | `0.9745` | `high` |
| `Q078` | `noul` | `YES` | `0.9698` | `high` |
| `Q079` | `noul` | `YES` | `0.8197` | `medium` |
| `Q080` | `noul` | `YES` | `0.9731` | `high` |
| `Q081` | `noul` | `YES` | `0.9060` | `high` |
| `Q082` | `noul` | `YES` | `0.9796` | `high` |
| `Q083` | `noul` | `YES` | `0.9767` | `high` |
| `Q084` | `noul` | `YES` | `0.9795` | `high` |
| `Q085` | `noul` | `YES` | `0.9507` | `high` |
| `Q086` | `noul` | `YES` | `0.7160` | `medium` |
| `Q087` | `noul` | `YES` | `0.9359` | `high` |
| `Q088` | `choice` | `user_space_only` | `0.9994` | `high` |
| `Q089` | `noul` | `YES` | `0.9873` | `high` |
| `Q090` | `noul` | `YES` | `0.8946` | `high` |
| `Q091` | `choice` | `fail_closed_stop` | `0.9940` | `high` |
| `Q092` | `noul` | `YES` | `0.9563` | `high` |
| `Q093` | `noul` | `YES` | `0.8978` | `high` |
| `Q094` | `noul` | `YES` | `0.9704` | `high` |
| `Q095` | `noul` | `YES` | `0.9669` | `high` |
| `Q096` | `noul` | `YES` | `0.9239` | `high` |
| `Q097` | `noul` | `YES` | `0.9206` | `high` |
| `Q098` | `noul` | `YES` | `0.7065` | `medium` |
| `Q099` | `noul` | `YES` | `0.7869` | `medium` |
| `Q100` | `noul` | `YES` | `0.9462` | `high` |
| `Q101` | `noul` | `YES` | `0.8409` | `medium` |
| `Q102` | `noul` | `YES` | `0.8720` | `high` |
| `Q103` | `noul` | `YES` | `0.8330` | `medium` |
| `Q104` | `noul` | `YES` | `0.9539` | `high` |
| `Q105` | `noul` | `YES` | `0.8946` | `high` |
| `Q106` | `choice` | `external_or_pure_rust` | `0.9963` | `high` |
| `Q107` | `noul` | `YES` | `0.9425` | `high` |
| `Q108` | `noul` | `YES` | `0.9528` | `high` |
| `Q109` | `noul` | `YES` | `0.9754` | `high` |
| `Q110` | `noul` | `YES` | `0.8820` | `high` |
| `Q111` | `noul` | `YES` | `0.9263` | `high` |
| `Q112` | `noul` | `YES` | `0.9838` | `high` |
| `Q113` | `noul` | `YES` | `0.8393` | `medium` |
| `Q114` | `noul` | `YES` | `0.9650` | `high` |
| `Q115` | `noul` | `YES` | `0.9387` | `high` |
| `Q116` | `noul` | `YES` | `0.9231` | `high` |
| `Q117` | `noul` | `YES` | `0.7207` | `medium` |
| `Q118` | `noul` | `YES` | `0.8314` | `medium` |
| `Q119` | `noul` | `YES` | `0.8968` | `high` |
| `Q120` | `noul` | `YES` | `0.8314` | `medium` |
| `Q121` | `noul` | `YES` | `0.8733` | `high` |
| `Q122` | `noul` | `YES` | `0.9302` | `high` |
