# Development Philosophy

Polydeck+ is an open-source personal-use project for its owner, primarily on the owner's Windows devices and later, if approved, Android devices. It is not a commercial service or enterprise product. Forks are welcome under the existing license; the project makes no third-party support or compatibility guarantees.

Prioritize, in order:

1. Practical functionality.
2. Excellent everyday experience for the owner.
3. Stability on the owner's devices.
4. Responsive performance.
5. Maintainable, understandable architecture.
6. Security and privacy protections proportionate to the actual product.

Give substantial weight to successful owner-executed runtime tests. Label evidence as owner-reported, owner-executed with artifacts, agent-verified runtime, automated, or pending. A missing agent-side result caused by environment limits is not an application failure. Do not convert unverified criteria into passes, but do not stop useful work or defer an important personal-use feature merely because exhaustive validation is unavailable.

Prefer bounded, reversible changes and concrete runtime checks. Investigate a blocker long enough to identify a practical cause and next action; avoid open-ended architecture studies, hypothetical enterprise environments, and repeated failed procedures without a new diagnostic basis. When a meaningful product trade-off exists, present it to the owner.

Keep these safeguards intact:

- Browser profiles and authentication data stay isolated and are never inspected, copied, or overwritten without explicit need and authorization.
- Credentials, cookies, and tokens are never requested or logged.
- External website content receives no privileged shell, filesystem, or application-command access.
- Cancellation, bounded work, callback ownership, and safe shutdown remain explicit in asynchronous features.
- Do not weaken browser, Windows, network, or certificate protections to make tests pass.

Feed Rewind is an owner-prioritized daily-use feature. Continue it through small, useful steps and weigh the working owner-tested isolated-world scroll prototype accordingly. Synthetic feasibility does not authorize production external-page execution: retain the fixed operation scope and obtain the required review before production integration. Missing exhaustive site or device coverage should remain clearly pending without blocking bounded progress that does not depend on it.

Follow the phase and scope decisions recorded in `docs/ROADMAP.md` and the current acceptance ledger. Do not add speculative platforms, frameworks, services, or dependencies.
