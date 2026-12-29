# ADR-022: Performance measurement

**Status:** Accepted; budgets to be defined

## Context

The brief asks for measured performance: the scan time of a 1,000-file library, interface fluidity and memory use (§03-B, p. 8). The results go in the technical documentation, under operations (§03-C, p. 10). The brief gives no thresholds, so the team sets its own.

## Technology choices

Definition of "scan time":

* A. Local indexing only: walking the folders, reading tags, recognizing names, writing to SQLite. Network enrichment is measured separately and runs in the background.
* B. Local indexing and network enrichment together.
  * Cons: external services limit the rate; MusicBrainz allows about 1 request per second, which is close to 17 minutes for 1,000 tracks (ADR-010).

## Decision

**A.**

* Test data: a script generates a reproducible synthetic library of 1,000 files (valid names and tags, minimal content), and an incremental rescan with about ten modified files is measured too.
* Method: Rust benchmarks for the scan and a script that outputs a results table, run in CI without blocking merges. The table feeds the "operations" documentation.
* **Budgets: to be defined.** Starting values, to adjust after measurements:
  * local scan of 1,000 files under 30 s;
  * incremental rescan with no change under 3 s;
  * focus movement under 100 ms;
  * smooth scrolling of a 1,000-item row (virtualized lists);
  * memory under 300 MB on the home screen and under 500 MB while playing and browsing;
  * startup to the home screen under 5 s.
* TODO: validate the budgets after measurements.

## Consequences

* Budgets remain proposals until measured on target computers; the memory budgets are currently exceeded ([Performance](../operations/performance.md)).

## Measurements

The first measurements, in a Linux container rather than on target hardware, are in [Performance](../operations/performance.md). Scan, start and focus budgets were met; the memory budgets were not. Smaller poster copies for tiles brought the memory after browsing 1,000 posters from about 930 to 985 MiB down to 770 to 790 MiB, still over the 500 MB budget. The expected virtualized lists are not implemented. No budget is changed until Linux and Windows computers have been measured.
