# Polydeck+ Project Vision

**Status:** Phase A study baseline  
**Date:** 2026-12-05

## Purpose

Polydeck+ is a lightweight, local, multi-column workspace browser. It places independent websites next to one another in a desktop window, using native operating-system WebViews for site content. It does not rebuild social networks from their APIs.

The initial target is Windows 11. A user should be able to open a small set of chosen sites, keep them visible at once, and return to the workspace with their site sessions intact.

## Product principles

- **Websites stay websites.** Render the sites themselves; do not scrape their pages or translate them into app-owned feeds.
- **Local first.** App settings and WebView profiles live on the user's machine. There is no Polydeck+ server and no required database.
- **Small surface area.** Use a Rust desktop shell, native WebViews, and only the frontend and native dependencies needed for the workspace.
- **Isolation by default.** Remote pages are untrusted. They must not receive local file, shell, filesystem, or app-command access.
- **Respect site flows.** Do not mask the user agent, bypass access controls, evade bot checks, or embed OAuth authorization where the provider disallows it.
- **Progressive layout.** Columns should remain usable at narrow widths and across common Windows display scaling settings.

## In scope for the proof of concept

- A local desktop shell with one to four configurable site columns.
- Direct navigation, back/forward, reload, loading/error state, and pop-up handling.
- Persistent browser profile(s), with explicit shared-session and isolated-session choices.
- Site compatibility evaluation for Bluesky, Reddit, LinkedIn, and a generic website.
- A basic RSS/Atom reader column as a separate, local feed-rendering mode.
- Portable-folder feasibility and an installable Windows package comparison.

## Out of scope

- Social-network API integrations, scraping, automated collection, or custom replicas of social feeds.
- A backend, cloud sync, account system, or required database.
- Circumventing provider restrictions or browser security controls.
- Production hardening, signing, or public distribution before the Phase E decision and separate scope approval.

## Independent PoC decision gates

**Technical GO** means native multi-WebView geometry and lifecycle work reliably; shared and isolated profiles behave as designed; authentication persists across app restarts; and remote site content cannot reach privileged application capabilities.

**Product GO** is a separate decision. It requires usable Bluesky personal timeline plus multiple lists/custom feeds, Reddit personal home feed, ordinary website authentication that persists, and column layouts narrow enough for daily browsing. LinkedIn remains optional. A technically sound shell that fails these workflows is not a successful product PoC.

The measurable criteria and benchmark method are in [POC_SPECIFICATION.md](POC_SPECIFICATION.md). Native RSS/Atom implementation is planned for Phase D after the Phase C core WebView spikes pass; it is not part of the initial spike.
