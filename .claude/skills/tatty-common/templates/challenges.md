# Template: Challenges

`<Prefix> - Challenges.md` is the permanent record of what each challenge attacked and what
came of it. Create it at the first challenge from the block below. From then on
`challenges.sh` is its only writer. Nothing is ever deleted: a challenge raised again with
new evidence is a new `CH` that names the earlier one.

Outcomes: `Open` · `Accepted` (the plan changed; the resolution names the IDs,
or reads `To apply: …` until the planner has changed the plan) · `Rebutted`
(the plan stands; the resolution gives the reason) · `Deferred` (to
the ideas list) · `Dismissed` (minor, not taken up).

```markdown
<header or tag block matching sibling docs>

# <Feature>: Challenges

- **Tech Plan:** <link>
- Each challenge comes from a helper that saw only the written documents and the code,
  not the conversation. A resolution that starts with "Settled by Claude" was told to the
  owner at the sign-off. The owner settled the others.

## At a glance
| CH | Stage | Severity | Target | Outcome |
|---|---|---|---|---|

<one section for each challenge follows, in order>
```

The layout of a section is in `tatty-plan/briefs/challenge.md`, for the helper that writes
it. The script adds the take and, as the challenge is decided and applied, rewrites its
last lines:

```markdown
- **Take:** *Recommend accept.* R4 assumes one trigger per change, but the handler is registered on every open.
- **Outcome:** Accepted
- **Resolution:** <date>: R4 reworded to cover a repeated trigger; new R12.
```
