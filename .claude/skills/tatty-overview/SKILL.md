---
name: tatty-overview
description: >
  Show how the features of a product stand, or of all products: the status of
  each, what it waits for, which ones clash, and how far its units are. Use when
  someone asks for an overview, an index or the state of all features, in plain
  words or with "/tatty-overview [product]". Changes and saves nothing. Not for
  one feature's units, which is tatty-build.
argument-hint: "[product]"
---

# tatty-overview

```
/tatty-overview              every product in the plans repository
/tatty-overview <product>    one product, by the name of its folder
```

Answers in one message. **Save nothing, change nothing and start nothing**, also
when something looks ready or wrong: say it, and name the skill that deals with it.

`<scripts>` is `${CLAUDE_SKILL_DIR}/../tatty-common/scripts`, and `<plans>` is the
checkout that `bash "<scripts>/plans-repo.sh"` prints. If that stops, say what it says,
and stop too.

## 1. Read

1. In `<plans>`, run `git switch main` and `git pull --ff-only`. If that fails, carry
   on: the script fetches `main` and reads the plans from there.
2. Run the script, with the product if one was named. Quote the names, because they
   contain spaces:

   ```
   bash "<scripts>/features.sh" overview "<plans>" "<product>"
   ```

   If it exits 2, say what it could not read, and stop. If there is no such product,
   name the ones there are. Never fill a gap from memory.

`features.sh -h` describes each line that it prints, and `units.sh -h` the state of
each unit. A `link` line says how a feature relates to another one:

| Link | In words |
|---|---|
| `needs` | It waits for the other feature, or for a part of it, because it needs something from it |
| `after` | Both change the same files, and this one waits for the other |
| `before` | Both change the same files, and this one goes first |
| `beside` | Both change the same files, and both go ahead |
| `undecided` | Both change the same files, and nobody has decided yet which goes first |

What the lines don't show by themselves:

- **A clash without an answer** is a `clash` line. It is printed under both features,
  and if a plan has noted it, that plan has an `undecided` link too. Count all of
  these as one clash for each pair of features. An `undecided` link without a `clash`
  line for the same pair is settled or out of date, so leave it out, unless one of
  the two has no list of files yet.
- **A link is over** once the other feature has shipped. If the other feature was
  dropped, `after`, `before` and `beside` are over too, but `needs` isn't. For a
  linked feature that isn't in the output, because it belongs to another product,
  read the Status line of its plan on `origin/main`.
- **Where a unit of another feature stands** is on that feature's own `unit` line. If
  it isn't in the output, run `units.sh` for that feature. Don't take it from the end
  of a line such as `# WU3 waits for ABC-2/WU1, Big map: waiting`: a unit that itself
  waits for a third feature is always called `waiting` there, even if it could start.

## 2. Answer

Send one message that can be read on a phone: short lines and no table. Call each
feature by its identifier and name, and a unit by its name in the breakdown. Leave
out unit numbers, other planning codes and the words that the scripts print. Name the
product of a feature only if there is more than one.

1. **What needs the owner.** If there is nothing, say so in one line.
   - Each clash without an answer, once for each pair: both features, the files in a
     few words, and the order that was asked for if an `undecided` link names one. End
     with `/tatty-plan <identifier>`, which settles it. If an owner has already asked
     for an order, take the other owner's feature, because that answer is missing.
     Otherwise take the feature that is less far along.
   - Each feature that needs something from a dropped one, with
     `/tatty-plan <identifier>` to change its plan.
2. **The unfinished features**, each with:
   - its status, in words;
   - what it waits for and where that stands, and what it clashes with and which goes
     first. For a clash without an answer, say only that it is open;
   - how many of its units are merged, being built and ready to start. A unit
     `in-review` or `out-of-date` counts as being built; say how many wait for a
     merge. If there are no units, say that it isn't split into units yet;
   - for an `unread` line, that its units can't be read, and the reason in words. Go
     on with the other features;
   - anything else on a `unit` line that starts with `# `, such as an approval that is
     still missing.
3. **The finished ones.** Shipped and dropped features in one line each, with the
   date. If there are more than ten together, give only how many shipped and how many
   were dropped.

If units are ready to start, end with the line `/tatty-build <identifier>`, which
lists them. Start none of them.
