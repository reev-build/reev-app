---
name: performance
description: Diagnose and fix real performance problems in web/mobile applications — measure before changing, find the dominant cost, and verify with numbers. Use when something is slow, janky, memory-heavy, or when optimizing startup, rendering, or bundle size.
---

# Performance

## Iron rule: measure first

Never optimize without a number. Get one baseline measurement (CDP trace, profiler, timing log) of the exact scenario the user perceives as slow — cold start, large list open, scroll. Your change is done when that number improves; a plausible fix without a before/after number is a hypothesis, not a result.

## Find the dominant cost, fix only that

Perceived slowness usually has one dominant cause out of these:

1. **A synchronous block before first paint** (building a big projection, parsing a large file). Fix: defer or stream — show a first frame from partial data, complete in the background.
2. **Re-render storms** (a store field that many components subscribe to changing in a loop). Fix: batch writes, narrow subscriptions, memoize the expensive subtree.
3. **Layout thrash / repaints on animation** (animating `width`, `background-position`, `blur`). Fix: animate `transform`/`opacity` only; freeze animation during scroll.
4. **Main-thread heavy work** (highlighting, diffing, markdown of 60 rows). Fix: workers, or upgrade/patch progressively off the critical path.
5. **Too much shipping** (bundle bytes, unused deps). Fix: lazy-load the heavy tail; keep the synchronous entry minimal. Beware over-fragmentation — many tiny chunks can regress TTI more than one medium bundle.
6. **Memory growth** (unbounded caches, retained DOM). Fix: LRU with an explicit cap; virtualize lists; release workers.

On mobile/WebView specifically: assume ~4–8x slower JS and half the memory of desktop. Measure on the device, not in desktop Chrome.

## Ordering of effort

Cheap wins first, and each needs a verification path:

- Delete work (an unused fetch, a duplicate parse) — always the first candidate.
- Defer work past first interaction.
- Shrink what must happen now.
- Parallelize only when the profile shows serial idle time.

## When you make a fix

- State the suspected dominant cost and the evidence for it in one sentence.
- Apply the single smallest change that addresses it.
- Re-measure the same scenario; report before → after. If it did not improve, revert and re-diagnose — do not stack speculative fixes.
- Leave a regression guard where cheap (a unit test on the cap/threshold you introduced, or a comment naming the measurement).

## Known traps

- Perceived vs actual: "loads everything" is often one slow synchronous step + repeated visible re-renders, not a data-volume problem. Instrument the window between action and first paint.
- Lazy-loading pages without explicit chunk control often fragments bundles and makes TTI worse. Measure, or use explicit vendor chunks.
- Caches fix repeat cost, not first cost. If the complaint is cold start, caching rarely helps; look at what runs before first frame.
