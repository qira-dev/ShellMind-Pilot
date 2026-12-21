# ShellMind Pilot (`smp`) — `d1.3-ultra` Round 2 Forensic Audit Report

- **Batch ID:** `smp-precode-audit-r2-2026-12-22`
- **Model:** `liquid-d1-3-ultra` (`d1.3-ultra`)
- **Ledger Sequences:** `13`, `14` (`quorum: FULL`, `errors: []`)
- **Totals (`60/60`):** `CONSENSUS: 4` · `UNCERTAIN: 5` · `YES: 51`
- **Cumulative Coverage (R1 + R2):** `122 + 60 = 182` zero-duplicate forensic questions

## Architectural Choice Verdicts & Non-YES Items

| ID | Type | Verdict | Prob | Confidence | Question (short) |
|---|---|---|---|---|---|
| `Q124` | `choice` | **`isolated_cache`** | `0.7583` | `medium` | Should `smp` share read-only OCR model weights with an existing `ShellMind-Vision` in... |
| `Q153` | `choice` | **`reject_busy`** | `0.9752` | `high` | If the user issues a new command (voice/CLI/UI) while a `drive` task is mid-execution... |
| `Q165` | `choice` | **`pause_elapsed`** | `0.5266` | `low` | When computing `deadline` for async CLI harness calls across OS sleep/suspend-resume,... |
| `Q169` | `noul` | **`UNCERTAIN`** | `0.5317` | `low_uncertain` | On laptops running on battery (`<20%` or OS power-saver mode), should `smp-kernel` au... |
| `Q170` | `noul` | **`UNCERTAIN`** | `0.4711` | `low_uncertain` | Should `smp-voice` unload heavy STT weights from RAM after an idle TTL (e.g., `5 min`... |
| `Q171` | `noul` | **`UNCERTAIN`** | `0.5858` | `low_uncertain` | Must `smp-ui` pause animation/status polling automatically when minimized, hidden to ... |
| `Q175` | `noul` | **`UNCERTAIN`** | `0.5661` | `low_uncertain` | Does `smp-ui` (`iced`) support complex script shaping (Bengali conjuncts, Arabic RTL ... |
| `Q176` | `noul` | **`UNCERTAIN`** | `0.4827` | `low_uncertain` | Should `smp-grammar` support localized command aliases (e.g., English + Bengali) load... |
| `Q179` | `choice` | **`keep_by_default`** | `0.9947` | `high` | Should `smp uninstall` default to **keeping** user playbooks/settings (asking explici... |

## Full Summary (`Q123–Q182`)

| ID | Type | Verdict | Prob | Confidence |
|---|---|---|---|---|
| `Q123` | `noul` | `YES` | `0.9338` | `high` |
| `Q124` | `choice` | `isolated_cache` | `0.7583` | `medium` |
| `Q125` | `noul` | `YES` | `0.9070` | `high` |
| `Q126` | `noul` | `YES` | `0.8499` | `medium` |
| `Q127` | `noul` | `YES` | `0.7207` | `medium` |
| `Q128` | `noul` | `YES` | `0.8935` | `high` |
| `Q129` | `noul` | `YES` | `0.9444` | `high` |
| `Q130` | `noul` | `YES` | `0.8409` | `medium` |
| `Q131` | `noul` | `YES` | `0.9666` | `high` |
| `Q132` | `noul` | `YES` | `0.6668` | `low` |
| `Q133` | `noul` | `YES` | `0.7606` | `medium` |
| `Q134` | `noul` | `YES` | `0.8543` | `high` |
| `Q135` | `noul` | `YES` | `0.8844` | `high` |
| `Q136` | `noul` | `YES` | `0.8180` | `medium` |
| `Q137` | `noul` | `YES` | `0.8733` | `high` |
| `Q138` | `noul` | `YES` | `0.8409` | `medium` |
| `Q139` | `noul` | `YES` | `0.7945` | `medium` |
| `Q140` | `noul` | `YES` | `0.9618` | `high` |
| `Q141` | `noul` | `YES` | `0.8469` | `medium` |
| `Q142` | `noul` | `YES` | `0.9317` | `high` |
| `Q143` | `noul` | `YES` | `0.9231` | `high` |
| `Q144` | `noul` | `YES` | `0.8957` | `high` |
| `Q145` | `noul` | `YES` | `0.8297` | `medium` |
| `Q146` | `noul` | `YES` | `0.8935` | `high` |
| `Q147` | `noul` | `YES` | `0.8571` | `high` |
| `Q148` | `noul` | `YES` | `0.8796` | `high` |
| `Q149` | `noul` | `YES` | `0.8145` | `medium` |
| `Q150` | `noul` | `YES` | `0.8297` | `medium` |
| `Q151` | `noul` | `YES` | `0.9163` | `high` |
| `Q152` | `noul` | `YES` | `0.7499` | `medium` |
| `Q153` | `choice` | `reject_busy` | `0.9752` | `high` |
| `Q154` | `noul` | `YES` | `0.9406` | `high` |
| `Q155` | `noul` | `YES` | `0.8557` | `high` |
| `Q156` | `noul` | `YES` | `0.9154` | `high` |
| `Q157` | `noul` | `YES` | `0.8377` | `medium` |
| `Q158` | `noul` | `YES` | `0.8514` | `high` |
| `Q159` | `noul` | `YES` | `0.9172` | `high` |
| `Q160` | `noul` | `YES` | `0.8362` | `medium` |
| `Q161` | `noul` | `YES` | `0.9215` | `high` |
| `Q162` | `noul` | `YES` | `0.9271` | `high` |
| `Q163` | `noul` | `YES` | `0.9117` | `high` |
| `Q164` | `noul` | `YES` | `0.8796` | `high` |
| `Q165` | `choice` | `pause_elapsed` | `0.5266` | `low` |
| `Q166` | `noul` | `YES` | `0.8484` | `medium` |
| `Q167` | `noul` | `YES` | `0.7184` | `medium` |
| `Q168` | `noul` | `YES` | `0.8681` | `high` |
| `Q169` | `noul` | `UNCERTAIN` | `0.5317` | `low_uncertain` |
| `Q170` | `noul` | `UNCERTAIN` | `0.4711` | `low_uncertain` |
| `Q171` | `noul` | `UNCERTAIN` | `0.5858` | `low_uncertain` |
| `Q172` | `noul` | `YES` | `0.7389` | `medium` |
| `Q173` | `noul` | `YES` | `0.7710` | `medium` |
| `Q174` | `noul` | `YES` | `0.8197` | `medium` |
| `Q175` | `noul` | `UNCERTAIN` | `0.5661` | `low_uncertain` |
| `Q176` | `noul` | `UNCERTAIN` | `0.4827` | `low_uncertain` |
| `Q177` | `noul` | `YES` | `0.8879` | `high` |
| `Q178` | `noul` | `YES` | `0.7606` | `medium` |
| `Q179` | `choice` | `keep_by_default` | `0.9947` | `high` |
| `Q180` | `noul` | `YES` | `0.9040` | `high` |
| `Q181` | `noul` | `YES` | `0.8314` | `medium` |
| `Q182` | `noul` | `YES` | `0.8484` | `medium` |
