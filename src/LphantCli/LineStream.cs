using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Threading;

namespace LphantCli
{
    /// <summary>
    /// Line-at-a-time stdin adapter for the 3.51 telnet session.
    ///
    /// The kernel expects socket-like input, not a pipe:
    ///  * its command loop calls StartsWith on a null line at EOF (the 1.08
    ///    kernel returned ""), and
    ///  * cg.l() builds a NEW StreamReader for every line, so bytes buffered by
    ///    the previous reader beyond the first newline are lost.
    ///
    /// A background thread reads stdin line by line; this stream serves at most
    /// one line per Read. At EOF it answers every read with "exit". Lines that a
    /// host command handles (see HostCommands) are not forwarded to the kernel.
    /// </summary>
    internal sealed class LineStream : Stream
    {
        private readonly object _gate = new object();
        private readonly Queue<byte[]> _lines = new Queue<byte[]>();
        private readonly Func<string, LineStream, bool> _hostCommand;
        private byte[] _current;
        private int _offset;
        private bool _sourceDone;

        public LineStream(Stream source, Func<string, LineStream, bool> hostCommand)
        {
            _hostCommand = hostCommand;
            Thread pump = new Thread(delegate() { Pump(source); });
            pump.IsBackground = true;
            pump.Name = "lphant-cli stdin";
            pump.Start();
        }

        public void EnqueueLine(string line)
        {
            Enqueue(Encoding.Default.GetBytes(line + "\n"));
        }

        public void RequestExit()
        {
            EnqueueLine("exit");
        }

        private void Pump(Stream source)
        {
            try
            {
                using (StreamReader reader = new StreamReader(source, Encoding.Default))
                {
                    string line;
                    while ((line = reader.ReadLine()) != null)
                    {
                        if (_hostCommand != null && _hostCommand(line, this))
                        {
                            continue;
                        }
                        Enqueue(Encoding.Default.GetBytes(line + "\n"));
                    }
                }
            }
            catch (Exception)
            {
                // stdin closed under us: fall through and finish the session.
            }

            lock (_gate)
            {
                _sourceDone = true;
                Monitor.PulseAll(_gate);
            }
        }

        private void Enqueue(byte[] line)
        {
            lock (_gate)
            {
                _lines.Enqueue(line);
                Monitor.PulseAll(_gate);
            }
        }

        public override int Read(byte[] buffer, int offset, int count)
        {
            if (count == 0)
            {
                return 0;
            }

            lock (_gate)
            {
                while (_current == null)
                {
                    if (_lines.Count > 0)
                    {
                        _current = _lines.Dequeue();
                        _offset = 0;
                        break;
                    }
                    if (_sourceDone)
                    {
                        // EOF: answer every further read with "exit". The pager
                        // may swallow one, the command loop then exits instead
                        // of calling StartsWith(null).
                        _current = Encoding.ASCII.GetBytes("exit\n");
                        _offset = 0;
                        break;
                    }
                    Monitor.Wait(_gate);
                }

                int n = Math.Min(count, _current.Length - _offset);
                Buffer.BlockCopy(_current, _offset, buffer, offset, n);
                _offset += n;
                if (_offset >= _current.Length)
                {
                    _current = null; // whole line served; do not expose the next one yet
                }
                return n;
            }
        }

        public override int ReadByte()
        {
            byte[] one = new byte[1];
            return Read(one, 0, 1) == 1 ? one[0] : -1;
        }

        public override bool CanRead { get { return true; } }
        public override bool CanSeek { get { return false; } }
        public override bool CanWrite { get { return false; } }
        public override long Length { get { throw new NotSupportedException(); } }
        public override long Position
        {
            get { throw new NotSupportedException(); }
            set { throw new NotSupportedException(); }
        }
        public override void Flush() { }
        public override long Seek(long offset, SeekOrigin origin) { throw new NotSupportedException(); }
        public override void SetLength(long value) { throw new NotSupportedException(); }
        public override void Write(byte[] buffer, int offset, int count) { throw new NotSupportedException(); }
    }
}
