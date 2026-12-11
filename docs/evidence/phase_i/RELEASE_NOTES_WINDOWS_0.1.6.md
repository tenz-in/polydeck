# Polydeck+ for Windows 0.1.6

Maintenance release.

- Removed experimental modifier-wheel interception that could not reliably receive input from native WebView2 content.
- Restored normal native wheel-message routing so website scrolling is not intercepted by the application.
- Retained existing horizontal workspace navigation and all other accepted functionality.
- Modifier-wheel column navigation is deferred as an optional future enhancement.

No configuration, workspace, browser-profile, or authentication data migration is required.
