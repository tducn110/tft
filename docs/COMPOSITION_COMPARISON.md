# Composition Comparison

## Purpose

Compare two Set 19 composition records side by side. This is a structural comparison tool, not a combat simulator or matchup predictor.

## Compared dimensions

- Core roster: shared champions and champions exclusive to A or B, matched by API champion ID.
- Core itemization: item differences for champions shared by both compositions.
- Core trait counts: counts each unique core champion once, then resolves active breakpoints from the catalog.
- Early-game roster: shared and exclusive transition/health-preservation units.
- Augments: shared and exclusive recommendations, normalized for Vietnamese diacritics.
- Unlock requirements: unlock hints attached to core or early-game champions.
- Positioning: reports different board indices for shared champions when both records provide a board index.
- Gold estimate: sums unique core champion purchase costs only. It excludes XP, rerolls, items, and other costs.

## Evidence and limitations

- The comparison uses the currently loaded catalog. It does not fetch a fresh tier list or infer missing data.
- Trait counts are derived from the catalog's champion-to-trait mapping and the composition's core units.
- Board indices are reference layouts, not proof that the live board has the same unit identity or placement.
- Placement statistics are intentionally not compared. The current composition schema does not retain consistent source/patch provenance for those statistics.
- The result does not predict which composition wins, counter relationships, transition probability, or expected placement. Those require separate matchup data and simulation.

## Validation

The comparison logic is a pure function in src/features/comps/compare.ts. Tests cover shared/exclusive units, item differences, core trait counts, early units, augment normalization, positioning differences, and static UI rendering.
