# Polydeck+ Roadmap

## Phase A: Technical Feasibility Study

- Define the product scope and constraints.
- Compare Tauri, Wry, WebView2, and Electron using current stable release data.
- Document profiles, login/session behavior, layouts, navigation, popups, OAuth, site compatibility, RSS, security, and deployment.
- Present a recommendation, fallback order, and measurable PoC criteria.
- **Exit gate:** Approved baseline. Approved on 2026-12-05; Phase C remains gated on Phase B review.

## Phase B: PoC Approval and Detailed Design

- Confirm the target Windows 11 build and benchmark hardware.
- Verify stable versions, Cargo features, child-WebView APIs, profile, permission, navigation, and popup controls against pinned sources.
- Separate Technical GO criteria from Product GO criteria.
- Defer RSS implementation and its dependencies until after the core Phase C architecture passes.
- Specify security capabilities, benchmark method, technical spike sequence, and fallback triggers.

**Deliverable:** [PHASE_B_DETAILED_DESIGN.md](PHASE_B_DETAILED_DESIGN.md)  
**Exit gate:** User review and approval of the detailed design. Stop here until approved.

## Phase C: Technical Spikes

- Implement only the minimum harness required by the approved spike sequence.
- Prove one-window native multi-WebView geometry and lifecycle.
- Prove persistent shared and isolated WebView2 profiles.
- Prove URL, popup, permission, and remote-content isolation policies.
- Capture comparative Microsoft Edge baselines with identical pages and test conditions.

**Exit gate:** **Technical GO** criteria pass; otherwise use the documented fallback or stop. Product GO is not implied.

## Phase D: Functional PoC

- Implement one-to-four columns, workspace persistence, navigation controls, profile selection, and narrow layout.
- Evaluate Bluesky personal timeline, lists/custom feeds, Reddit personal home feed, and ordinary website authentication.
- Implement planned RSS/Atom support only after the Phase C technical gate passes and after a separately reviewed dependency choice.
- Keep LinkedIn as an optional compatibility target.
- Document site limitations without bypassing provider controls.

**Exit gate:** **Product GO** criteria pass independently of Technical GO. A technical pass alone is not product success.

## Phase E: Post-PoC Decision

Review reliability, site compatibility, runtime update burden, support expectations, and distribution costs. Decide whether to harden the prototype, change technology, narrow supported sites/platforms, or stop. Production work, signing, public release, and any account/data features require a separate scope decision.

## Change control

The release snapshot in [TECHNOLOGY_COMPARISON.md](TECHNOLOGY_COMPARISON.md) is dated 2026-12-05. Refresh stable versions and vendor policy pages before Phase C, especially Tauri/Wry APIs, WebView2 runtime distribution, Electron supported releases, and OAuth/provider requirements.
