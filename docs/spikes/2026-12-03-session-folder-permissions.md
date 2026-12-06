# Which session folders macOS guards

Run by the owner on 2026-12-04, macOS 27.2.1, on the owner's own account.

## The probe

A small Swift program in a minimal `.app` with a bundle id macOS had not seen (`local.spike.perm1`), ad-hoc signed and launched with `open`, so it did not inherit Terminal's permissions. Each step did one thing to one folder, `stat` or `list` (`opendir` and `readdir`), and wrote only the folder, the mode and `errno`. It opened no file and recorded no entry name. `~/Documents` was the control.

## Results

| Step | Folder | Mode | `errno` | Prompt (owner's report) |
| --- | --- | --- | --- | --- |
| 1 | `~/.claude/projects` | stat | 0 | none |
| 2 | `~/.claude/projects` | list | 0 | none |
| 3 | `~/.codex/sessions` | stat | 0 | none |
| 4 | `~/.codex/sessions` | list | 0 | none |
| 5 | `~/Documents` (control) | stat | 0 | none |
| 6 | `~/Documents` (control) | list | 1 (EPERM) | prompt shown, owner disallowed it |

## Verdict

The control raised a prompt, so the round counts.

- `~/.claude/projects`: no macOS permission needed to stat or list it.
- `~/.codex/sessions`: no macOS permission needed to stat or list it.

By the rule in the slice 1 plan, Task 1, no permission needed means proceed. This also meets the condition that held the merge while counting is on from first launch: macOS raises no prompt for either folder.

## What this does not show

- The probe was ad-hoc signed. It was not repeated with the signed release identity; the plan asks for that only if one of the two folders had raised a prompt or `EPERM`.
- It opened no file inside either folder.
- One machine and one macOS version.
- The prompt's wording at step 6 was not recorded.
