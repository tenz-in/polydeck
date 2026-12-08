param(
    [Parameter(Mandatory = $false)]
    [ValidateRange(1024, 65535)]
    [int]$Port = 49173
)

$ErrorActionPreference = 'Stop'
$listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Parse('127.0.0.1'), $Port)
$counts = [System.Collections.Generic.Dictionary[string, int]]::new([System.StringComparer]::Ordinal)
$fixtureHtml = @'
<!doctype html><html><head><meta charset="utf-8"><title>Polydeck F5.2A local fixture</title>
<style>body{font:16px Segoe UI,sans-serif;background:#f3f7fc;color:#1d2d42;margin:24px}section{max-width:680px;padding:20px;border:1px solid #cad8e9;border-radius:10px;background:white}code{color:#174f9d}pre{white-space:pre-wrap}</style></head><body>
<section><h1>Local request-filter fixture</h1><p>All requests stay on <code>127.0.0.1</code>. No external sites or profiles are used.</p>
<p>Expected blocked scripts: <code>/common/ad.js</code> (EasyList), <code>/analytics/analytics.js</code> (EasyPrivacy).</p>
<p>Expected allowed script: <code>/assets/allowed.js</code>.</p><pre id="flags">Waiting for requests…</pre><pre id="counts">Waiting for loopback server…</pre></section>
<script>window.fixtureFlags={ad:false,tracker:false,allowed:false};</script>
<script src="/common/ad.js"></script><script src="/analytics/analytics.js"></script><script src="/assets/allowed.js"></script>
<script>setInterval(async()=>{document.querySelector('#flags').textContent='Loaded scripts: '+JSON.stringify(window.fixtureFlags);try{const r=await fetch('/counts',{cache:'no-store'});document.querySelector('#counts').textContent='Loopback request counts: '+JSON.stringify(await r.json())}catch{}},700)</script>
</body></html>
'@
$assets = @{
    '/common/ad.js' = 'window.fixtureFlags.ad=true;'
    '/analytics/analytics.js' = 'window.fixtureFlags.tracker=true;'
    '/assets/allowed.js' = 'window.fixtureFlags.allowed=true;'
}

try {
    $listener.Start()
    Write-Host "Synthetic-only fixture listening at http://127.0.0.1:$Port/fixture.html"
    Write-Host 'Press Ctrl+C in this window to stop. It records only local request paths in memory.'
    while ($true) {
        $client = $listener.AcceptTcpClient()
        try {
            $stream = $client.GetStream()
            $reader = [System.IO.StreamReader]::new($stream, [System.Text.Encoding]::ASCII, $false, 1024, $true)
            $requestLine = $reader.ReadLine()
            if ([string]::IsNullOrWhiteSpace($requestLine)) { continue }
            while ($true) { $header = $reader.ReadLine(); if ([string]::IsNullOrEmpty($header)) { break } }
            $parts = $requestLine.Split(' ')
            $path = if ($parts.Length -gt 1) { ([System.Uri]::new("http://127.0.0.1$($parts[1])")).AbsolutePath } else { '/' }
            if (-not $counts.ContainsKey($path)) { $counts[$path] = 0 }
            $counts[$path]++
            $status = '200 OK'; $type = 'text/plain; charset=utf-8'; $body = [byte[]]@()
            if ($path -eq '/fixture.html') { $type = 'text/html; charset=utf-8'; $body = [System.Text.Encoding]::UTF8.GetBytes($fixtureHtml) }
            elseif ($path -eq '/counts') { $type = 'application/json; charset=utf-8'; $body = [System.Text.Encoding]::UTF8.GetBytes(($counts | ConvertTo-Json -Compress)) }
            elseif ($assets.ContainsKey($path)) { $type = 'text/javascript; charset=utf-8'; $body = [System.Text.Encoding]::UTF8.GetBytes($assets[$path]) }
            elseif ($path -eq '/favicon.ico') { $status = '204 No Content' }
            else { $status = '404 Not Found'; $body = [System.Text.Encoding]::UTF8.GetBytes('not found') }
            $headerText = "HTTP/1.1 $status`r`nContent-Type: $type`r`nContent-Length: $($body.Length)`r`nCache-Control: no-store`r`nConnection: close`r`n`r`n"
            $headerBytes = [System.Text.Encoding]::ASCII.GetBytes($headerText)
            $stream.Write($headerBytes, 0, $headerBytes.Length)
            if ($body.Length -gt 0) { $stream.Write($body, 0, $body.Length) }
            $stream.Flush()
        } finally {
            $client.Dispose()
        }
    }
} finally {
    $listener.Stop()
}
