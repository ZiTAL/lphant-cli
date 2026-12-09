using System;
using System.IO;
using System.Threading;

namespace LphantCli
{
    /// <summary>
    /// Single-instance guard.
    ///
    /// The GUI uses the named mutex "{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}".
    /// Mono on Linux does not implement named mutexes across processes (verified:
    /// two processes both acquire it), so on Unix we additionally take an advisory
    /// lock on a file in the Lphant configuration directory. The GUI's config is
    /// protected by the file lock for our instances; the GUI itself is Windows-only.
    /// </summary>
    internal sealed class InstanceLock : IDisposable
    {
        private readonly FileStream _file;
        private readonly Mutex _mutex;
        private bool _disposed;

        private InstanceLock(FileStream file, Mutex mutex)
        {
            _file = file;
            _mutex = mutex;
        }

        public static InstanceLock Acquire(string configDir, out string error)
        {
            error = null;
            try
            {
                Directory.CreateDirectory(configDir);
            }
            catch (Exception ex)
            {
                error = "cannot create config directory '" + configDir + "': " + ex.Message;
                return null;
            }

            Mutex mutex = null;
            if (Environment.OSVersion.Platform == PlatformID.Win32NT)
            {
                // Same name as the GUI: a running GUI or CLI blocks a second kernel.
                mutex = new Mutex(false, "{lphantbt-DD14EC11-CB90-4956-B8F4-F5D6D708DC33}");
                try
                {
                    if (!mutex.WaitOne(0, false))
                    {
                        error = "another lphant kernel is already running";
                        mutex.Dispose();
                        return null;
                    }
                }
                catch (AbandonedMutexException)
                {
                    // Previous owner died; we now own the mutex.
                }
            }

            string path = Path.Combine(configDir, ".lphant.lock");
            FileStream file = null;
            try
            {
                file = new FileStream(path, FileMode.OpenOrCreate, FileAccess.ReadWrite, FileShare.ReadWrite);
                file.Lock(0, 1);
            }
            catch (Exception ex)
            {
                if (file != null)
                {
                    file.Dispose();
                }
                if (mutex != null)
                {
                    try { mutex.ReleaseMutex(); } catch (Exception) { }
                    mutex.Dispose();
                }
                error = "another lphant kernel is already running (lock: " + path + ")";
                if (!(ex is IOException) && !(ex is UnauthorizedAccessException))
                {
                    error += ": " + ex.Message;
                }
                return null;
            }

            return new InstanceLock(file, mutex);
        }

        public void Dispose()
        {
            if (_disposed)
            {
                return;
            }
            _disposed = true;
            if (_file != null)
            {
                try { _file.Unlock(0, 1); } catch (Exception) { }
                try { _file.Dispose(); } catch (Exception) { }
            }
            if (_mutex != null)
            {
                try { _mutex.ReleaseMutex(); } catch (Exception) { }
                try { _mutex.Dispose(); } catch (Exception) { }
            }
        }
    }
}
