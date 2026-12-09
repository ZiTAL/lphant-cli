using System;
using System.Runtime.InteropServices;
using System.Threading;

namespace LphantCli
{
    /// <summary>
    /// Turns SIGINT (Ctrl-C), SIGTERM and SIGHUP into a clean session exit, so the
    /// kernel always runs CloseKernel (l7.b()) and saves config.xml/known.met.
    /// A second signal force-exits immediately.
    /// </summary>
    internal sealed class SignalGuard : IDisposable
    {
        private delegate void NativeHandler(int signum);

        [DllImport("libc")]
        private static extern IntPtr signal(int signum, NativeHandler handler);

        // Fields kept alive for the lifetime of the process.
        private static SignalGuard _active;
        private static NativeHandler _handler;

        private const int SIGINT = 2;
        private const int SIGHUP = 1;
        private const int SIGTERM = 15;

        private readonly bool _nativeInstalled;
        private Action _action;
        private int _count;
        private bool _disposed;

        public SignalGuard()
        {
            _active = this;
            _handler = Handle;
            Console.CancelKeyPress += OnCancelKey;

            _nativeInstalled = Environment.OSVersion.Platform != PlatformID.Win32NT;
            if (_nativeInstalled)
            {
                // SIGINT stays with the runtime (CancelKeyPress); install the rest.
                signal(SIGTERM, _handler);
                signal(SIGHUP, _handler);
            }
        }

        /// <summary>
        /// Registers the shutdown action. If a signal already arrived before the
        /// session existed, the action runs immediately.
        /// </summary>
        public void SetAction(Action action)
        {
            _action = action;
            if (Volatile.Read(ref _count) > 0 && action != null)
            {
                action();
            }
        }

        private static void Handle(int signum)
        {
            SignalGuard guard = _active;
            if (guard != null)
            {
                guard.Trigger();
            }
        }

        private void OnCancelKey(object sender, ConsoleCancelEventArgs e)
        {
            e.Cancel = true; // keep the process alive for a clean shutdown
            Trigger();
        }

        private void Trigger()
        {
            int count = Interlocked.Increment(ref _count);
            if (count > 1)
            {
                Environment.Exit(130);
            }

            Action action = _action;
            if (action != null)
            {
                try
                {
                    action();
                }
                catch (Exception)
                {
                    Environment.Exit(130);
                }
            }
        }

        public void Dispose()
        {
            if (_disposed)
            {
                return;
            }
            _disposed = true;
            Console.CancelKeyPress -= OnCancelKey;
            if (_nativeInstalled)
            {
                // Restore the default disposition so a late signal terminates us.
                signal(SIGTERM, null);
                signal(SIGHUP, null);
            }
            _active = null;
        }
    }
}
