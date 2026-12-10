using System;
using System.IO;
using eLePhant.Types;

namespace eLePhant.eDonkey;

internal class CedonkeyServerConexion : CConnection
{
	private CServer m_Server;

	public CedonkeyServerConexion(CServer in_server)
		: base(in_server.IP, in_server.Port, null)
	{
		m_Server = in_server;
	}

	protected override void OnConnected(IAsyncResult ar)
	{
		base.OnConnected(ar);
		if (m_socket.Connected)
		{
			m_Server.LastConnection = DateTime.Now.Ticks;
			m_Server.ResetFails();
			m_Server.Connected = true;
			m_Server.SendHello();
		}
	}

	public override void OnTimeOut()
	{
	}

	protected override void OnConnectionFail(byte reason)
	{
		if (m_Server != null)
		{
			m_Server.Connected = false;
			if (!m_Server.DisconectedByUser)
			{
				switch ((Protocol.ConnectionReason)reason)
				{
				case Protocol.ConnectionReason.CannotConnect:
					m_Server.IncFails(1);
					break;
				case Protocol.ConnectionReason.ClosedConnection:
					m_Server.IncFails(2);
					break;
				case Protocol.ConnectionReason.NullPacket:
					m_Server.IncFails(3);
					break;
				case Protocol.ConnectionReason.NullID:
					m_Server.IncFails(4);
					break;
				case Protocol.ConnectionReason.InvalidHeader:
					m_Server.IncFails(5);
					break;
				}
			}
			else
			{
				string arg = "";
				switch ((Protocol.ConnectionReason)reason)
				{
				case Protocol.ConnectionReason.CannotConnect:
					arg = CKernel.Globalization["SRV_DOWN"];
					break;
				case Protocol.ConnectionReason.ClosedConnection:
					arg = CKernel.Globalization["SRV_DISCONNECTED"];
					break;
				case Protocol.ConnectionReason.NullPacket:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				case Protocol.ConnectionReason.NullID:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				case Protocol.ConnectionReason.InvalidHeader:
					arg = CKernel.Globalization["SRV_FULL"];
					break;
				}
				CLog.Log(Constants.Log.Info, "SRV_NOTCONNECT", m_Server.Name, arg);
			}
			if (m_Server != null)
			{
				m_Server.DisconectedByUser = false;
			}
			if (m_Server != null && m_Server.LastSearch != null)
			{
				m_Server.LastSearch.OnTCPSearchEnded();
			}
		}
		CloseConnection();
		m_Server = null;
	}

	protected override void ProcessDonkeyPacket(ref byte[] packet)
	{
		if (m_Server == null)
		{
			return;
		}
		try
		{
			switch ((Protocol.ServerCommand)m_DonkeyHeader.Command)
			{
			case Protocol.ServerCommand.ServerMessage:
				m_Server.SetMessage(packet);
				break;
			case Protocol.ServerCommand.IDChange:
			{
				string arg = "low ID";
				bool isHighID = false;
				BinaryReader binaryReader = new BinaryReader(new MemoryStream(packet));
				uint num = binaryReader.ReadUInt32();
				if (binaryReader.PeekChar() >= 0)
				{
					m_Server.TCPFlags = binaryReader.ReadUInt32();
					if (binaryReader.PeekChar() >= 0)
					{
						m_Server.MainPort = (ushort)binaryReader.ReadUInt32();
					}
				}
				else
				{
					m_Server.TCPFlags = 0u;
				}
				if (num != 0)
				{
					if (m_Server.ConnectionReady())
					{
						if (num > 16777216)
						{
							arg = "high ID";
							isHighID = true;
							CKernel.ServersList.LowIDRetryHelper.GotHighID();
						}
						else if (CKernel.ServersList.LowIDRetryHelper.ShouldRetry())
						{
							CLog.Log(Constants.Log.Info, CKernel.Globalization["LOW_ID_RETRY"], m_Server.Description);
							CKernel.ServersList.ActiveServer = null;
							CloseConnection();
							break;
						}
						CLog.Log(Constants.Log.Notify, "SRV_NEW_ID", arg, num);
						CKernel.ServersList.ActiveServer.IsHighID = isHighID;
						CKernel.ServersList.ActiveServer.UserID = num;
						CKernel.Preferences.SetProperty("ID", num);
					}
				}
				else
				{
					OnConnectionFail(4);
				}
				break;
			}
			case Protocol.ServerCommand.SearchResult:
				m_Server.ProcessSearchResults(packet);
				break;
			case Protocol.ServerCommand.FoundSources:
				m_Server.ProcessSources(new MemoryStream(packet));
				break;
			case Protocol.ServerCommand.ServerState:
				m_Server.UpdateState(packet);
				break;
			case Protocol.ServerCommand.ServerIdent:
				m_Server.ProcessDescription(packet);
				break;
			case Protocol.ServerCommand.ServerList:
				m_Server.ProcessServerList(packet);
				break;
			case Protocol.ServerCommand.CallBackRequested:
				m_Server.ProcessCallBackResponse(packet);
				break;
			}
		}
		catch (Exception)
		{
			CLog.Log(Constants.Log.Verbose, "SRV_PAQ_TCP_ERROR", m_DonkeyHeader.Command);
		}
	}

	protected override void ProcessMulePacket(ref byte[] packet)
	{
		ProcessDonkeyPacket(ref packet);
	}
}
