# Usage counting, slice 1: speed tests

One run on 2026-12-03 at `bc5a99fb`, release build, on generated files. No real session file was read. One-minute load average was 2.36 before and 8.35 after.

## Commands

From `src-tauri/`, with `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `HANGER_TEST_HOME` and `USAGE_PERF_DIR` unset:

```
cargo test --release --test usage_perf -- --ignored --nocapture --test-threads=1
```

Then, with `USAGE_PERF_DIR` set to an empty temporary folder:

```
cargo test --release --test usage_perf generate_into_usage_perf_dir -- --ignored --nocapture
/usr/bin/time -l <built usage_perf test binary> --ignored --exact sweep_usage_perf_dir --nocapture
```

## Output

```
backfill: 270 MB, 45 files, 3675 calls written, 3675 rows, first sweep 93.528541ms
append: 26 MB over 12 files, 396 calls, unchanged sweep 491.833µs, sweep after the append 11.985166ms, over 11.493333ms
1,600 files: 1600 rows, one commit per file; first sweep 1.059071667s, unchanged sweep 11.058709ms
test result: ok. 4 passed; 0 failed

generated 301 MB, 3676 calls, near-cap line 33554361 bytes
swept 301 MB: 3676 rows in 332.356625ms
        0.37 real         0.13 user         0.05 sys
           103383040  maximum resident set size
            94175832  peak memory footprint
```

All runs exited 0.

## Against the budgets

| Measure | Budget | Measured |
| --- | --- | --- |
| First sweep, 270 MB in 45 files | 1.0 s | 94 ms |
| 26 MB appended, over an unchanged sweep | 25 ms | 11.5 ms |
| First sweep, 1,600 one-call files | 30 s | 1.06 s |
| Unchanged sweep, 1,600 files | 50 ms | 11 ms |
| Peak memory, 301 MB sweep | 150 MB | 103 MB |

## Slice 2: the generated-folder sweep

Run by the owner on 2026-12-04 at `ef7831b6`, release build, one-minute load average 3.62. The same two commands as above, `USAGE_PERF_DIR` set to a temporary folder.

```
generated 301 MB, 3676 calls, near-cap line 33554361 bytes
swept 301 MB: 3676 rows in 173.091791ms
        0.19 real         0.13 user         0.04 sys
           104071168  maximum resident set size
            94405208  peak memory footprint
exit: 0
```

Peak memory 104 MB against the 150 MB budget.

## What this does not show

The files were written moments before they were read, so most of them were probably still in the disk cache. A first read of older files from disk was not measured.

## The progress indicator

The owner ruled that a progress indicator shows for any read still running after 1 second. The 1,600-file first sweep passed 1 second even here, so the indicator can show. Slice 2's two progress tasks stay.
