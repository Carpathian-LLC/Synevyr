---
name: independent-review
description: When Synevyr work may be called done, and how to run the review that earns it. Load after any builder agent reports, before telling the user anything is done, fixed, finished or ready, and before launching a reviewer agent. Covers what the reviewer brief carries, what it must leave out, and the words to use until review is finished.
---

# Independent review

A builder writes the code and the tests that check it, so its tests check what it believed the code should do. Its report is a claim. The reviewer exists to find what the builder could not see.

## The brief

Give the reviewer:

- the files or diff scope
- the user's request in the user's own words
- any decision the user made that the code must follow

Leave out what the builder said it did, its test counts, any "verified" line, and your own view of whether it works. A reviewer handed a conclusion confirms it.

## Running it

1. Launch `subagent_type: "reviewer"`. One reviewer per change, covering every file it touched.
2. The reviewer fixes what it confirms, failing test first. If someone else fixes a finding, those files need review again.
3. Tell the user the work is reviewed only when a finished reviewer read every changed file at its final content.

## Keywords

review, reviewer, independent review, done, finished, fixed, ready, built not reviewed, reviewer brief, verdict, builder report
