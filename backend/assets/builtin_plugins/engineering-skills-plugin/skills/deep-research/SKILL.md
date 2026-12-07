---
name: deep-research
description: Systematic multi-source research with verification and citations — plan, search, read, cross-check, and synthesize into an evidence-backed report. Use for market/technical/literature research, due diligence, or any question that needs sources beyond a single page.
---

# Deep Research

## Method (plan → search → read → verify → synthesize)

1. **Plan** — decompose the question into 3–6 sub-questions a search engine can answer. Write them down first; they become the report skeleton.
2. **Search broadly** — multiple independent queries per sub-question (different phrasings, both specific and general). Prioritize primary sources: official docs, standards, changelogs, filings, papers.
3. **Read before citing** — never cite a result from its snippet. Fetch the page and confirm it actually says the claim.
4. **Cross-check every load-bearing fact** against a second independent source. Numbers and dates especially: a single unverified number is a liability, mark it as such or drop it.
5. **Synthesize** — the report answers the original question first (TLDR), then per-sub-question findings with inline sources, then what remains uncertain.

## Quality rules

- Every factual claim in the final report carries a source link. Claims without one get labeled "unverified".
- Record retrieval dates for volatile facts (prices, versions, star counts).
- Distinguish facts, sources' claims, and your inference — say which is which.
- Time-box: if search results keep circling one weak source, state that the evidence is thin instead of padding.
- Contradiction between sources is a finding — present both with sources, then judge which is more credible and why.

## Tooling notes

- Use the available web fetch/browser tools for both search queries and reading pages; prefer fetching a search results page or API (e.g. search engines' HTML endpoints) over assuming cached knowledge.
- Long reports: write incrementally to a file, don't hold the whole report in the response.
- For questions about the user's own data/repo, prefer local evidence (grep/git log) over web claims.
