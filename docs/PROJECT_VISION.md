# Polydeck+ Project Vision

**Status:** Product strategy baseline for Phase C
**Date:** 2026-12-05

## Purpose

Polydeck+ is a lightweight, local, multi-column workspace browser. It places independent websites next to one another in a desktop window, using native operating-system WebViews for site content. It does not rebuild social networks from their APIs.

Polydeck+ is an open-source personal project for its owner, primarily on the owner's Windows devices and future Android devices. It is not a commercial or enterprise service; third parties may fork it under the existing license without support or compatibility guarantees.

The initial target is Windows 11. A user should be able to open a small set of chosen sites, keep them visible at once, and return to the workspace with their site sessions intact.

## Product principles

- **Desktop first.** Complete, validate, and stabilise the Windows desktop application before starting additional platforms.
- **Reading first.** Polydeck+ is primarily for personal information consumption and browsing in a multi-column workspace.
- **Local first.** App settings and WebView profiles live on the user's machine. There is no Polydeck+ server and no required database.
- **Minimal dependencies.** Use only the frontend and native dependencies needed for the workspace. Do not build speculative cross-platform abstractions before they are needed.
- **Native website rendering.** Render websites themselves in native WebViews wherever practical; do not scrape pages or translate them into app-owned social feeds.
- **No unnecessary replication.** Do not recreate existing social-network functions as dedicated Polydeck+ features while ordinary website rendering already provides them.
- **Isolation by default.** Remote pages are untrusted. They must not receive local file, shell, filesystem, or app-command access.
- **Respect site flows.** Do not mask the user agent, bypass access controls, evade bot checks, or embed OAuth authorization where the provider disallows it.
- **Progressive layout.** Columns should remain usable at narrow widths and across common Windows display scaling settings.

## Development philosophy

Prioritize practical functionality, an excellent everyday experience, stability on the owner's devices, responsive performance, understandable architecture, and proportionate security/privacy protections. Give substantial weight to successful owner-run tests. Keep environment limitations distinct from application defects, and record unverified criteria as pending rather than treating missing agent evidence as a failure. Favor bounded, reversible implementations; do not prolong theoretical investigations or defer owner-prioritized features only because exhaustive validation is unavailable. Preserve profile isolation, credential protection, external-content privilege boundaries, and essential cancellation/lifecycle safeguards.

## Platform priorities

1. **Windows desktop:** Current development priority. Finish and stabilise this application before starting additional platform work.
2. **Android:** Future smartphone and tablet application, initially distributed through sideloadable APKs. Reuse platform-independent Rust logic and UI components where practical after desktop stabilisation.
3. **Browser extension:** Optional long-term exploration for Chrome, Edge, and other Chromium browsers; no current development priority.
4. **Standalone webapp:** No development is currently planned.

Do not introduce Android dependencies, browser-extension infrastructure, synchronisation services, or cross-platform scaffolding during Phase C.

## Functional priorities

### Primary platform workflows

- **Bluesky:** Main feed, user lists, and custom feeds. Multiple independent Bluesky columns must be supported at once and share the corresponding persistent Bluesky authentication session.
- **Reddit:** Personalised home feed and individual communities (subreddits). Multiple independent Reddit columns must be supported at once and share the corresponding persistent Reddit authentication session.
- **Generic websites:** Preserve direct URL-based native WebView rendering and ordinary website authentication. Keep navigation and session behavior independent per column where the selected profile allows it.

### Secondary and optional workflows

- **RSS/Atom:** Secondary reading feature planned for Phase D, after the core native WebView architecture is validated and a minimal parser/dependency choice is approved.
- **LinkedIn:** Optional future compatibility exploration only. It is not a mandatory compatibility target or acceptance criterion.

Prioritise reading and browsing, independent website columns, persistent authentication sessions, workspace organisation, layout customisation, performance, stability, and security. Do not use platform APIs, scraping, or custom-feed replicas to deliver the Bluesky and Reddit workflows; display those sites through native WebViews.

Do not add dedicated posting, commenting, reactions, or cross-posting until the core product is mature and a separate scope is approved. Existing interactive features offered by the original websites may remain available inside their native WebViews; do not artificially disable them. Dedicated posting is an optional long-term expansion.

## In scope for the proof of concept

- A local desktop shell with one to four configurable site columns.
- Direct navigation, back/forward, reload, loading/error state, and pop-up handling.
- Persistent browser profile(s), with explicit shared-session and isolated-session choices.
- Primary compatibility evaluation for Bluesky and Reddit workflows, plus ordinary generic websites.
- Secondary RSS/Atom reader column as a separate, local feed-rendering mode, subject to the Phase D dependency review.
- Optional LinkedIn compatibility exploration only, outside mandatory PoC acceptance.
- Portable-folder feasibility and an installable Windows package comparison.

## Out of scope

- Social-network API integrations, scraping, automated collection, or custom replicas of social feeds.
- A backend, cloud sync, account system, or required database.
- Circumventing provider restrictions or browser security controls.
- Production hardening, signing, or public distribution before the Phase E decision and separate scope approval.

## Independent PoC decision gates

**Technical GO** means native multi-WebView geometry and lifecycle work reliably; shared and isolated profiles behave as designed; authentication persists across app restarts; and remote site content cannot reach privileged application capabilities.

**Product GO** is a separate decision. It requires usable Bluesky main feed, at least one user list and one custom feed; Reddit personal home feed and at least one subreddit; multiple independent same-platform columns that share their platform's persistent authentication session; ordinary website authentication that persists; and column layouts narrow enough for daily browsing. RSS/Atom is a secondary Phase D feature and LinkedIn is optional. A technically sound shell that fails the primary workflows is not a successful product PoC.

The measurable criteria and benchmark method are in [POC_SPECIFICATION.md](POC_SPECIFICATION.md). Native RSS/Atom implementation is planned for Phase D after the Phase C core WebView spikes pass; it is not part of the initial spike.
