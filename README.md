# CompassNorth

**Plan smarter. Move safer. Get home.**

CompassNorth is an offline-first safety and decision copilot for hikers,
cyclists, trail runners, campers and outdoor enthusiasts across the
United States and Canada.

It helps users answer three practical questions before and during an outing:

1. Can I do this route today?
2. Am I still within my safe time window?
3. If conditions change, what is the best alternative?

## Current status

This repository contains the initial Rust workspace for CompassNorth:

- `cn-domain`: core domain models, including routes and user profiles.
- `cn-risk`: initial risk-assessment engine.
- `cn-cli`: command-line interface for testing the risk engine.

## Run the risk engine

```bash
cargo run -p cn-cli -- \
  --distance-km 18.4 \
  --elevation-gain-m 420 \
  --temperature-c 28 \
  --wind-kmh 18 \
  --precipitation-mm 2 \
  --thunderstorm-probability 0.6 \
  --hours-until-sunset 4 \
  --water-liters 2
