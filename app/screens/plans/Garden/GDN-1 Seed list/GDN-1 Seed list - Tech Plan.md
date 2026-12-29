# GDN-1 Seed list: Tech Plan

- **Status:** Signed off 2026-03-04
- **ID:** GDN-1
- **Owner:** sam
- **Revision:** 2
- **Repository:** `acme/garden`
- **Claude Project:** [Garden](https://claude.ai/code/project/chan_garden) · [planning thread](https://claude.ai/code/project/chan_garden?thread=cmsg_seeds)

## In short
The app keeps a list of your seeds, and says when to sow each one. See the
[breakdown](<GDN-1 Seed list - Task Breakdown.md>) for the units, or
[a guide to sowing](https://example.com/sowing).

## Requirements
- **R1:** Every seed has a name, a packet date and a place in the garden. ^r1
- **R2:** The list says which seeds to sow this week, by the rule in CD1. ^r2
- **R3:** Old packets are marked, because fewer of their seeds come up. ^r3

## Other Features
| Feature | Link | Files or reason |
|---|---|---|
| GDN-2 | beside | `src/beds.rs` |

## Core Decisions
| ID | Decision | Why | Rejected | Applies to |
|---|---|---|---|---|
| CD1 | A seed is due from four weeks before the last frost until two weeks after it | It fits most vegetables, and needs one date only | A date for each seed, which nobody would enter | R2 |
| CD2 | The list is one file, `seeds.json` | It is small, and easy to back up | A database | R1, R3 |

## Implementation Plan

### §1. The file
The list is read once, when the app starts (R1).

```json
{ "name": "Runner bean", "packet": "2026-01-15", "bed": "South wall", "note": "Soak the seeds overnight before you sow them" }
```

> A packet without a date counts as old.

**Done when:**
- [x] A seed is still there after a restart.
- [ ] A broken file is reported, and nothing in it is lost.

### §2. The week
1. Read the date of the last frost.
2. Mark every seed that is due (CD1).
3. Mark the old packets (R3).
