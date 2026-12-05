# Phase C DNS and HTTPS diagnostic

**Date:** 2026-12-05  
**Result:** The observed DNS failure is confined to the Codex execution environment. No Windows DNS, proxy, WebView2, or Polydeck navigation-security setting was changed.

## Procedure and observations

The same three hostnames were checked from the default Codex execution environment and from the Windows host: `bsky.app`, `www.reddit.com`, and `example.com`.

| Surface | DNS observation | HTTPS observation |
|---|---|---|
| Codex execution environment | Resolver lookups failed for all three names. `curl.exe -I` exited with resolver error 6. | Not reachable because DNS resolution failed. |
| Windows host | All three names resolved using the configured Windows WLAN DNS path. | Direct `curl.exe -I` reached the HTTPS endpoints. Reddit and example.com returned successful HTTP responses. Bluesky returned HTTP 405 to HEAD after the connection, confirming that DNS/TCP/TLS reached the service; no further request was necessary for this diagnostic. |
| Microsoft Edge | `https://example.com/` loaded in a task-created Edge tab. | Page rendered. |
| Polydeck+ WebView2 | `https://example.com/` loaded in a native child WebView. | Example Domain page rendered. |

Windows host inspection showed the WLAN resolver set to the local gateway and both WinHTTP and WinINET configured for direct access (no proxy). This rules out the Codex shell's DNS failure being caused by the tested Windows resolver configuration, system proxy settings, Tauri URL guard, or WebView2 networking. The app and Edge both rendered the external HTTPS control page. The inference is scoped to these hosts and requests; it is not a general audit of every firewall, proxy, or WebView2 policy.

## Reproduction on the Windows host

1. In Edge, open `https://example.com/` and confirm the page renders.
2. In Polydeck+, enter `https://example.com/` in the local shell and open it in a site column.
3. In an ordinary host PowerShell, run:

   ```powershell
   Resolve-DnsName example.com
   curl.exe -I https://example.com/
   ```

Compare those host results with the Codex task shell. Do not change DNS, proxy, firewall, or Windows security settings as part of this check.

## Limits

This diagnostic did not inspect browser cookies or authenticated site state. It did not use a proxy workaround, user-agent override, DNS override, API, or scraping. Reddit's later in-app request displayed its anti-bot challenge; that challenge is a separate site interaction and is being left to the user.
