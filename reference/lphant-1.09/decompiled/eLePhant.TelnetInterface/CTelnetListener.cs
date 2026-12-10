using System.Collections;
using System.Net;
using System.Net.Sockets;
using System.Threading;
using eLePhant.Types;
using eLePhant.eDonkey;

namespace eLePhant.TelnetInterface;

public class CTelnetListener : TcpListener
{
	private const int MAX_TELNET_SESSIONS = 10;

	private Thread m_ServerThread;

	private ArrayList m_Connections;

	public new bool Start()
	{
		bool result;
		try
		{
			m_ServerThread = new Thread(m_ListenerProc);
			m_ServerThread.Name = "Telnet listener";
			base.Start();
			result = true;
			m_ServerThread.Start();
		}
		catch
		{
			result = false;
			CLog.Log(Constants.Log.Verbose, "PORT_INUSE", 4662);
		}
		return result;
	}

	public new void Stop()
	{
		try
		{
			base.Stop();
			foreach (Socket connection in m_Connections)
			{
				if (connection != null)
				{
					connection.Shutdown(SocketShutdown.Both);
					connection.Close();
				}
			}
			m_Connections.Clear();
			if (m_ServerThread != null && m_ServerThread.IsAlive)
			{
				m_ServerThread.Abort();
			}
		}
		catch
		{
		}
	}

	public CTelnetListener(ushort port)
		: base(IPAddress.Any, port)
	{
		m_Connections = new ArrayList();
	}

	public CTelnetListener()
		: base(IPAddress.Any, 2003)
	{
		m_Connections = new ArrayList();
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
				socket.Blocking = true;
			}
			catch
			{
			}
			if (socket != null)
			{
				if (m_Connections.Count >= 10)
				{
					Socket socket2 = (Socket)m_Connections[0];
					m_Connections.Remove(socket2);
					socket2.Shutdown(SocketShutdown.Both);
					socket2.Close();
					socket2 = null;
				}
				m_Connections.Add(socket);
				Thread thread = new Thread(m_SessionProc);
				thread.Start();
				Thread.Sleep(3000);
			}
		}
	}

	~CTelnetListener()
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

	private void m_SessionProc()
	{
		Socket socket = (Socket)m_Connections[m_Connections.Count - 1];
		NetworkStream networkStream = new NetworkStream(socket);
		CTelnetSession cTelnetSession = null;
		try
		{
			cTelnetSession = new CTelnetSession(CKernel.InterfaceGateway[0], networkStream, networkStream, in_IsLocal: false);
		}
		catch
		{
			cTelnetSession?.DisconnectSession();
		}
		if (m_Connections.Contains(socket))
		{
			m_Connections.Remove(socket);
		}
		try
		{
			if (socket != null)
			{
				socket.Shutdown(SocketShutdown.Both);
				socket.Close();
				socket = null;
			}
		}
		catch
		{
		}
	}
}
