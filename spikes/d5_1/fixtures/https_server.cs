using System;
using System.IO;
using System.Net;
using System.Net.Security;
using System.Net.Sockets;
using System.Security.Authentication;
using System.Security.Cryptography;
using System.Security.Cryptography.X509Certificates;
using System.Text;
using System.Threading;

internal static class HttpsFixtureServer
{
    private static int Main(string[] args)
    {
        string output = args[0];
        RSA rsa = RSA.Create(2048);
        var request = new CertificateRequest("CN=feed.test", rsa, HashAlgorithmName.SHA256, RSASignaturePadding.Pkcs1);
        var san = new SubjectAlternativeNameBuilder();
        san.AddDnsName("feed.test");
        request.CertificateExtensions.Add(san.Build());
        request.CertificateExtensions.Add(new X509BasicConstraintsExtension(true, false, 0, true));
        request.CertificateExtensions.Add(new X509KeyUsageExtension(X509KeyUsageFlags.DigitalSignature | X509KeyUsageFlags.KeyEncipherment, true));
        var eku = new OidCollection();
        eku.Add(new Oid("1.3.6.1.5.5.7.3.1"));
        request.CertificateExtensions.Add(new X509EnhancedKeyUsageExtension(eku, true));
        X509Certificate2 generated = request.CreateSelfSigned(DateTimeOffset.UtcNow.AddMinutes(-2), DateTimeOffset.UtcNow.AddHours(2));
        string pfxPassword = Guid.NewGuid().ToString("N");
        X509Certificate2 cert = new X509Certificate2(
            generated.Export(X509ContentType.Pfx, pfxPassword), pfxPassword,
            X509KeyStorageFlags.Exportable | X509KeyStorageFlags.PersistKeySet);
        generated.Dispose();
        File.WriteAllBytes(Path.Combine(output, "root.der"), cert.Export(X509ContentType.Cert));

        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        int port = ((IPEndPoint)listener.LocalEndpoint).Port;
        File.WriteAllText(Path.Combine(output, "port.txt"), port.ToString());
        try
        {
            while (!File.Exists(Path.Combine(output, "stop")))
            {
                if (!listener.Pending()) { Thread.Sleep(20); continue; }
                TcpClient client = listener.AcceptTcpClient();
                File.AppendAllText(Path.Combine(output, "server-error.log"), "accepted\n");
                try { Serve(client, cert, output, port); }
                catch (Exception ex) { File.AppendAllText(Path.Combine(output, "server-error.log"), ex.ToString() + "\n"); }
                finally { client.Close(); }
            }
        }
        finally
        {
            listener.Stop();
            try
            {
                RSA privateKey = cert.GetRSAPrivateKey();
                if (privateKey is RSACng)
                    ((RSACng)privateKey).Key.Delete();
                else if (privateKey is RSACryptoServiceProvider)
                    ((RSACryptoServiceProvider)privateKey).PersistKeyInCsp = false;
                if (privateKey != null) privateKey.Dispose();
                File.WriteAllText(Path.Combine(output, "key-cleanup.txt"), "deleted");
            }
            catch (Exception ex)
            {
                File.WriteAllText(Path.Combine(output, "key-cleanup.txt"), "failed: " + ex.ToString());
            }
            cert.Dispose();
            rsa.Dispose();
        }
        return 0;
    }

    private static void Serve(TcpClient client, X509Certificate2 cert, string output, int port)
    {
        using (var ssl = new SslStream(client.GetStream(), false))
        {
            ssl.AuthenticateAsServer(cert, false, SslProtocols.Tls12, false);
            File.AppendAllText(Path.Combine(output, "server-error.log"), "handshake-ok\n");
            var reader = new StreamReader(ssl, Encoding.ASCII, false, 1024, true);
            string requestLine = reader.ReadLine();
            if (requestLine == null) return;
            var headers = new System.Collections.Generic.Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            string line;
            while (!String.IsNullOrEmpty(line = reader.ReadLine()))
            {
                int colon = line.IndexOf(':');
                if (colon > 0) headers[line.Substring(0, colon).Trim()] = line.Substring(colon + 1).Trim();
            }
            File.AppendAllText(Path.Combine(output, "requests.log"), requestLine + "|" + (headers.ContainsKey("Host") ? headers["Host"] : "") + "\n");
            string path = requestLine.Split(' ')[1];
            if (path == "/slow-header") Thread.Sleep(1500);
            if (path == "/slow-redirect-1" || path == "/slow-redirect-2") Thread.Sleep(150);
            string status = "200 OK";
            string extra = "";
            byte[] body = Encoding.UTF8.GetBytes("fixture-ok");
            bool chunked = false;
            bool slowBody = false;
            switch (path)
            {
                case "/feed": body = Encoding.UTF8.GetBytes("<rss version=\"2.0\"><channel><title>Fixture feed</title><item><guid>one</guid><title>Entry one</title></item></channel></rss>"); break;
                case "/redirect-relative": status = "302 Found"; extra = "Location: ../ok\r\n"; body = new byte[0]; break;
                case "/redirect-query": status = "302 Found"; extra = "Location: ?next=1\r\n"; body = new byte[0]; break;
                case "/redirect-absolute": status = "302 Found"; extra = "Location: https://feed.test:" + port + "/ok\r\n"; body = new byte[0]; break;
                case "/redirect-downgrade": status = "302 Found"; extra = "Location: http://feed.test:" + port + "/ok\r\n"; body = new byte[0]; break;
                case "/redirect-private": status = "302 Found"; extra = "Location: https://127.0.0.1:" + port + "/ok\r\n"; body = new byte[0]; break;
                case "/slow-redirect-1": status = "302 Found"; extra = "Location: /slow-redirect-2\r\n"; body = new byte[0]; break;
                case "/slow-redirect-2": status = "302 Found"; extra = "Location: /ok\r\n"; body = new byte[0]; break;
                case "/loop0": case "/loop1": case "/loop2": case "/loop3": case "/loop4": case "/loop5": case "/loop6":
                    status = "302 Found"; int n = (Int32.Parse(path.Substring(5)) + 1) % 7; extra = "Location: /loop" + n + "\r\n"; body = new byte[0]; break;
                case "/short-body": extra = "Content-Length: 100\r\n"; body = Encoding.ASCII.GetBytes("short"); break;
                case "/long-body": extra = "Content-Length: 5\r\n"; body = Encoding.ASCII.GetBytes("12345EXTRA"); break;
                case "/compressed": extra = "Content-Encoding: gzip\r\n"; body = new byte[10]; break;
                case "/chunked-large": chunked = true; body = new byte[2 * 1024 * 1024 + 1]; break;
                case "/slow-body": extra = "Content-Length: 10\r\n"; body = new byte[0]; slowBody = true; break;
            }
            string framing = chunked ? "Transfer-Encoding: chunked\r\n" : (extra.Contains("Content-Length:") ? "" : "Content-Length: " + body.Length + "\r\n");
            byte[] header = Encoding.ASCII.GetBytes("HTTP/1.1 " + status + "\r\nConnection: close\r\n" + framing + extra + "\r\n");
            ssl.Write(header, 0, header.Length); ssl.Flush();
            if (chunked)
            {
                byte[] size = Encoding.ASCII.GetBytes(body.Length.ToString("x") + "\r\n");
                ssl.Write(size, 0, size.Length); ssl.Write(body, 0, body.Length); ssl.Write(Encoding.ASCII.GetBytes("\r\n0\r\n\r\n"), 0, 7);
            }
            else if (slowBody)
            {
                byte[] half = Encoding.ASCII.GetBytes("12345"); ssl.Write(half, 0, half.Length); ssl.Flush(); Thread.Sleep(1500); ssl.Write(half, 0, half.Length);
            }
            else if (path == "/long-body") ssl.Write(body, 0, body.Length);
            else if (body.Length > 0) ssl.Write(body, 0, body.Length);
            ssl.Flush();
        }
    }
}
