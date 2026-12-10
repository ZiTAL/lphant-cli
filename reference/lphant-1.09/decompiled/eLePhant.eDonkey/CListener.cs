using System;
using System.Net;
using System.Net.Sockets;
using System.Threading;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CListener : TcpListener
{
	private Thread m_ServerThread;

	public new bool Start()
	{
		bool result;
		try
		{
			m_ServerThread = new Thread(m_ListenerProc);
			m_ServerThread.Name = "TCP listener";
			base.Start();
			result = true;
			m_ServerThread.Start();
		}
		catch
		{
			result = false;
			CLog.Log(Constants.Log.Verbose, "PORT_INUSE", CKernel.Preferences.GetUShort("TCPPort"));
		}
		return result;
	}

	public new void Stop()
	{
		try
		{
			base.Stop();
			if (m_ServerThread != null && m_ServerThread.IsAlive)
			{
				m_ServerThread.Abort();
			}
		}
		catch
		{
		}
	}

	public CListener(ushort port)
		: base(IPAddress.Any, port)
	{
	}

	public CListener()
		: base(IPAddress.Any, CKernel.Preferences.GetUShort("TCPPort"))
	{
		base.Server.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.ReuseAddress, 1);
	}

	private void m_ListenerProc()
	{
		Thread.Sleep(1000);
		while (m_ServerThread.IsAlive && base.Active)
		{
			Socket socket = null;
			try
			{
				socket = AcceptSocket();
				socket.Blocking = false;
			}
			catch
			{
			}
			if (socket != null)
			{
				if (CKernel.IPFilter == null || !CKernel.IPFilter.BlockIP(BitConverter.ToUInt32(((IPEndPoint)socket.RemoteEndPoint).Address.GetAddressBytes(), 0)))
				{
					new CConnection(socket);
					continue;
				}
				CLog.Log(Constants.Log.Verbose, "IP_BLOCKED", ((IPEndPoint)socket.RemoteEndPoint).Address.ToString(), CKernel.IPFilter.BlockedIPDescription);
				socket.Shutdown(SocketShutdown.Both);
				socket.Close();
			}
		}
	}

	~CListener()
	{
		base.Stop();
		try
		{
			if (m_ServerThread != null && m_ServerThread.IsAlive)
			{
				m_ServerThread.Abort();
			}
		}
		catch
		{
		}
	}
}
