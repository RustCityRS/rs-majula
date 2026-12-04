# Checking the 647 specs: pilot and cost

How spec entries get checked is in the feature-spec skill ("Checking a spec"). This file records
what the checking costs, measured on a pilot before running it on every spec.

## Routing
- **Haiku 5.5** checks entries whose sources are text only (wiki revision, Void, 289). Each
  prompt stays under 100k tokens, where Haiku's lower price applies.
- **Sonnet 5.5** checks entries that cite a recording, because it has to look at video frames.
- Entries sourced only from the cache are not sent: the cache is the game data itself.
- About 10 entries per agent, one brief per agent (`verify_brief.py --model haiku|sonnet`).

## Pilot, 4 December 2026
List prices (platform.claude.com pricing page, checked 4 December 2026), per million tokens:
Haiku 5.5 $0.10 in, $0.50 out, $0.01 cache read (prompts up to 100k); Sonnet 5.5 $2 in,
$10 out, $0.10 cache read.

| Spec | Model | Entries | Result | Cost | Per entry | Largest prompt |
|---|---|---|---|---|---|---|
| romeo_and_juliet | Haiku | 4 | 3 ok, 1 conflict (reward-qp) | $0.0061 | $0.0015 | 31k |
| imp_catcher | Haiku | 10 | 10 ok | $0.0109 | $0.0011 | 42k |
| imp_catcher | Sonnet (video crops) | 10 | 10 ok (d001-d010) | $0.1512 | $0.015 | 42k |

Notes:
- romeo_and_juliet reward-qp: Haiku chose the cache's 0 quest points over the wiki's 5 because the
  cache is game data. That is not a reason, so the entry was set back to "unresolved" by hand.
  The brief's conflict rule now says never to pick a side because of its source kind.
- The imp_catcher Haiku agent opened the full wiki page 5 times: the printed excerpt lines are
  too short for long `step-*` facts.
- `spec_check` on imp_catcher after the pilot: 20 checks ok, 0 bad, 0 errors.

## Estimate for every spec
| Model | Entries | Specs | Briefs | Estimated cost |
|---|---|---|---|---|
| Haiku | 3,654 | 175 | 443 | about $4.40 |
| Sonnet | 35 | 9 | 10 | about $0.53 |

About $5 at list prices for one checking pass over all 191 quest specs.
