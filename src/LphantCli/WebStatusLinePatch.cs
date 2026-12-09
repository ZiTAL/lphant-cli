using System;
using System.IO;
using System.Security.Cryptography;
using System.Text;

namespace LphantCli
{
    /// <summary>
    /// Lphant 3.51 builds the HTTP status line as "HTTP/1.x 200 ok" (also 302,
    /// 404 and 500). Modern clients reject that protocol token ("Unsupported
    /// HTTP/1 subversion"), so the built-in web interface is unusable as shipped.
    ///
    /// The literal lives four times in the #US metadata heap as UTF-16. Replacing
    /// "HTTP/1.x" with "HTTP/1.1" is byte-for-byte the same length, so no metadata
    /// rebuild is needed. We never modify the shipped file: a patched sibling
    /// assembly is written next to it (same directory keeps Language/config
    /// resolution intact) or, if that directory is read-only, into a cache copy.
    /// </summary>
    internal static class WebStatusLinePatch
    {
        private static readonly byte[] OldStatus = Encoding.Unicode.GetBytes("HTTP/1.x");
        private static readonly byte[] NewStatus = Encoding.Unicode.GetBytes("HTTP/1.1");
        private const string PatchedName = "eLePhant.http11.dll";

        public static int CountOccurrences(string dllPath)
        {
            return CountOccurrences(File.ReadAllBytes(dllPath));
        }

        private static int CountOccurrences(byte[] data)
        {
            int count = 0;
            int index = 0;
            while ((index = IndexOf(data, OldStatus, index)) >= 0)
            {
                count++;
                index += OldStatus.Length;
            }
            return count;
        }

        /// <summary>
        /// Returns the path of an assembly with the status line fixed, or the
        /// original path when no patch is needed or possible.
        /// </summary>
        public static string Prepare(string kernelDll, out string note)
        {
            note = null;
            byte[] original;
            try
            {
                original = File.ReadAllBytes(kernelDll);
            }
            catch (Exception)
            {
                return kernelDll;
            }

            int occurrences = CountOccurrences(original);
            if (occurrences == 0)
            {
                return kernelDll;
            }

            byte[] patched = (byte[])original.Clone();
            int index = 0;
            while ((index = IndexOf(patched, OldStatus, index)) >= 0)
            {
                Buffer.BlockCopy(NewStatus, 0, patched, index, NewStatus.Length);
                index += NewStatus.Length;
            }
            string expected = Sha256(patched);

            string dir = Path.GetDirectoryName(kernelDll);
            string sibling = Path.Combine(dir, PatchedName);
            if (TryWrite(sibling, patched, expected))
            {
                note = "web UI: patched HTTP/1.x -> HTTP/1.1 (" + occurrences +
                       " occurrences) in " + sibling;
                return sibling;
            }

            // Read-only kernel directory: build a private copy in the cache.
            try
            {
                string cache = Path.Combine(CacheRoot(), "kernel-" + Sha256(original).Substring(0, 12) + "-http11");
                string target = Path.Combine(cache, PatchedName);
                if (!File.Exists(target) || Sha256(File.ReadAllBytes(target)) != expected)
                {
                    CopyTree(dir, cache, PatchedName);
                    File.WriteAllBytes(target, patched);
                }
                note = "web UI: patched HTTP/1.x -> HTTP/1.1 (" + occurrences +
                       " occurrences) in cached copy " + target;
                return target;
            }
            catch (Exception ex)
            {
                note = "web UI: cannot patch HTTP/1.x (" + ex.Message + "); the browser UI will fail";
                return kernelDll;
            }
        }

        private static bool TryWrite(string path, byte[] data, string expectedSha)
        {
            try
            {
                if (File.Exists(path) && Sha256(File.ReadAllBytes(path)) == expectedSha)
                {
                    return true;
                }
                string temp = path + ".tmp" + System.Diagnostics.Process.GetCurrentProcess().Id;
                File.WriteAllBytes(temp, data);
                if (File.Exists(path))
                {
                    File.Delete(path);
                }
                File.Move(temp, path);
                return Sha256(File.ReadAllBytes(path)) == expectedSha;
            }
            catch (Exception)
            {
                return false;
            }
        }

        private static void CopyTree(string sourceDir, string targetDir, string skipName)
        {
            Directory.CreateDirectory(targetDir);
            foreach (string file in Directory.GetFiles(sourceDir))
            {
                string name = Path.GetFileName(file);
                if (string.Equals(name, skipName, StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(name, "eLePhant.dll", StringComparison.OrdinalIgnoreCase))
                {
                    continue;
                }
                File.Copy(file, Path.Combine(targetDir, name), true);
            }
            foreach (string dir in Directory.GetDirectories(sourceDir))
            {
                CopyTree(dir, Path.Combine(targetDir, Path.GetFileName(dir)), skipName);
            }
        }

        private static string CacheRoot()
        {
            string xdg = Environment.GetEnvironmentVariable("XDG_CACHE_HOME");
            if (!string.IsNullOrEmpty(xdg))
            {
                return Path.Combine(xdg, "lphant-cli");
            }
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "lphant-cli", "cache");
        }

        private static int IndexOf(byte[] haystack, byte[] needle, int start)
        {
            for (int i = start; i <= haystack.Length - needle.Length; i++)
            {
                bool match = true;
                for (int j = 0; j < needle.Length; j++)
                {
                    if (haystack[i + j] != needle[j])
                    {
                        match = false;
                        break;
                    }
                }
                if (match)
                {
                    return i;
                }
            }
            return -1;
        }

        private static string Sha256(byte[] data)
        {
            using (SHA256 sha = SHA256.Create())
            {
                StringBuilder sb = new StringBuilder();
                foreach (byte b in sha.ComputeHash(data))
                {
                    sb.Append(b.ToString("x2"));
                }
                return sb.ToString();
            }
        }
    }
}
