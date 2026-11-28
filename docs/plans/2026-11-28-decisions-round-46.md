# Round 46: one gap only you can accept

Wave 1 so far:

- **MCP phase 2** is merged into local `main` (`4bb65a7`), and its live check
  (G4) passed. You approved, undid and declined real proposals on a Codex
  server and a skill. Every config came back byte for byte, and the store
  counts didn't move.
- **Per-project overrides (P2)** are built and reviewed. All ten tasks are
  done, all four gates pass, and the counts match. The live checks for Claude
  Code and Codex passed.
- **Engine status (P7)** and **Recent changes and presets (P4)** are close
  behind. **`gh skill` (P5)** starts next.

P2 can't merge yet, because one of its live checks is unfinished, and
`verification.md` says an unfinished check needs your written acceptance.
Your standing order covers my calls, but not this.

**The gap:** Gemini CLI writes. On this machine, Gemini has no trusted folder.
That's why the check so far only showed Hanger correctly refusing to switch
(nothing written). The write itself, switch a Gemini server off in one
repository, see `gemini mcp list` read it as blocked, then Undo, needs one
folder trusted in Gemini, and Hanger may never write trust.

The code and its tests cover the write. What's missing is seeing it work
against a real Gemini CLI.

:::question
How should P2's Gemini write check be closed?

- [ ] I'll trust the folder now — `cd ~/Documents/Codex/2026-08-05/ih && gemini`, choose "Trust folder", quit; you run the check, then merge
- [ ] Accept the gap in writing — merge P2 now, and the Gemini write check runs later as a TODO
- [ ] Hold P2's merge until I can do it

Recommended: Accept the gap in writing — merge P2 now, and the Gemini write check runs later as a TODO (it unblocks P3 and P6, which wait on P2; the refusal path is already proven live)
:::

## Answer (Karthik, 2026-11-28)

**Accept the gap in writing.** P2 merges without Gemini's write-half live check, and the check becomes TODO T28.
