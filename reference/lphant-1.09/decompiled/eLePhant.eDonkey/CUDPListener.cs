using System;
using System.IO;
using System.Net;
using System.Net.Sockets;
using eLePhant.Types;

namespace eLePhant.eDonkey;

public class CUDPListener
{
	private Socket m_UDPListenerSocket;

	private byte[] m_UDPSendPacket;

	private byte[] m_UDPReceivePacket;

	private IPEndPoint m_RemoteIPEndPoint;

	private EndPoint m_RemoteEndPoint;

	private bool m_PortIsAccesible;

	public bool PortIsAccesible => m_PortIsAccesible;

	public void Start()
	{
		try
		{
			m_PortIsAccesible = false;
			m_UDPSendPacket = new byte[5000];
			m_UDPReceivePacket = new byte[5000];
			m_UDPListenerSocket = new Socket(AddressFamily.InterNetwork, SocketType.Dgram, ProtocolType.Udp);
			IPEndPoint localEP = new IPEndPoint(IPAddress.Any, CKernel.Preferences.GetUShort("UDPPort"));
			m_UDPListenerSocket.Bind(localEP);
			m_ReceivePacket();
		}
		catch
		{
			CLog.Log(Constants.Log.Verbose, "PORT_INUSE", CKernel.Preferences.GetUShort("UDPPort"));
		}
	}

	public void Close()
	{
		m_UDPListenerSocket.Shutdown(SocketShutdown.Both);
		m_UDPListenerSocket.Close();
		m_UDPListenerSocket = null;
	}

	private void m_ReceivePacket()
	{
		m_RemoteIPEndPoint = new IPEndPoint(IPAddress.Any, 0);
		m_RemoteEndPoint = m_RemoteIPEndPoint;
		try
		{
			m_UDPListenerSocket.BeginReceiveFrom(m_UDPReceivePacket, 0, 5000, SocketFlags.None, ref m_RemoteEndPoint, m_OnUDPPacketReceived, null);
		}
		catch (Exception)
		{
			if (m_UDPReceivePacket == null)
			{
				m_UDPReceivePacket = new byte[5000];
			}
			if (m_UDPListenerSocket != null)
			{
				m_ReceivePacket();
			}
		}
	}

	private void m_OnUDPPacketReceived(IAsyncResult ar)
	{
		int num = 0;
		try
		{
			num = m_UDPListenerSocket.EndReceiveFrom(ar, ref m_RemoteEndPoint);
		}
		catch
		{
		}
		if (num > 0)
		{
			switch ((Protocol.ProtocolType)m_UDPReceivePacket[0])
			{
			case Protocol.ProtocolType.eMule:
			{
				byte command3 = m_UDPReceivePacket[1];
				MemoryStream packet3 = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
				m_ProcessUDPPacket(command3, ref packet3);
				break;
			}
			case Protocol.ProtocolType.eDonkey:
			{
				byte command2 = m_UDPReceivePacket[1];
				MemoryStream packet2 = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
				m_ProcessServerUDPPacket(command2, ref packet2);
				break;
			}
			case Protocol.ProtocolType.WebCache:
			{
				byte command = m_UDPReceivePacket[1];
				MemoryStream packet = new MemoryStream(m_UDPReceivePacket, 2, num - 2);
				m_ProcessWebCacheUDPPacket(command, ref packet);
				break;
			}
			}
		}
		m_ReceivePacket();
	}

	private void m_ProcessUDPPacket(byte command, ref MemoryStream packet)
	{
		try
		{
			switch ((Protocol.ClientCommandExtUDP)command)
			{
			case Protocol.ClientCommandExtUDP.ReaskFilePing:
			{
				if (!m_PortIsAccesible)
				{
					CLog.Log(Constants.Log.Info, "UDP_PORT_IS_OPEN");
				}
				m_PortIsAccesible = true;
				CFileReaskUDP cFileReaskUDP = new CFileReaskUDP(packet);
				byte[] fileHash = cFileReaskUDP.FileHash;
				CElement cElement = CKernel.FilesList[fileHash];
				MemoryStream memoryStream;
				if (cElement == null)
				{
					memoryStream = new MemoryStream(2);
					new CFileNotFoundUDP(memoryStream);
				}
				else
				{
					m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
					CClient foundClient = null;
					ushort num = CKernel.Queue.RefreshClientUDP(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)m_RemoteIPEndPoint.Port, ref foundClient);
					if (num <= 0)
					{
						memoryStream = new MemoryStream(2);
						new CQueueFullUDP(memoryStream);
					}
					else
					{
						memoryStream = new MemoryStream(4);
						new CQueuePositionUDP(memoryStream, num, cElement.File.ChunksStatus, foundClient.VersionUDP);
					}
				}
				SendPacketUDP(memoryStream.GetBuffer(), m_RemoteIPEndPoint);
				break;
			}
			case Protocol.ClientCommandExtUDP.ReaskAck:
			{
				m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
				CClient client = CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null);
				if (client != null)
				{
					if (packet.Length > 2 && client.VersionUDP > 3)
					{
						packet.Seek(0L, SeekOrigin.Begin);
						client.ProcessChunksStatus(packet, udpConnection: true, null);
					}
					BinaryReader binaryReader = new BinaryReader(packet);
					ushort qR = binaryReader.ReadUInt16();
					client.ProcessUDPReask(qR);
					packet.Close();
					packet = null;
				}
				break;
			}
			case Protocol.ClientCommandExtUDP.QueueFull:
				CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null)?.ProcessUDPReask(0);
				break;
			case Protocol.ClientCommandExtUDP.FileNotFound:
			{
				CClient client = CKernel.ClientsList.GetClient(BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), 0, 0u, null);
				if (client != null && client.DownloadElement != null && client.DownloadElement.SourcesList != null)
				{
					client.DownloadElement.SourcesList.RemoveSource(client);
				}
				break;
			}
			case Protocol.ClientCommandExtUDP.CachedBlock:
			{
				CCmdCachedBlock cCmdCachedBlock = new CCmdCachedBlock(packet);
				CClient client = CKernel.ClientsList.GetClient(cCmdCachedBlock.IPClient, 0, 0u, null);
				CKernel.WebCache.AddCachedBlock(cCmdCachedBlock, client);
				break;
			}
			default:
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_UDP_PACKET", command);
				break;
			}
		}
		catch (Exception)
		{
			CLog.Log(Constants.Log.Verbose, "CLI_PAQ_UDP_ERROR", command);
		}
	}

	private void m_ProcessWebCacheUDPPacket(byte command, ref MemoryStream packet)
	{
		try
		{
			Protocol.ClientCommandExtUDP clientCommandExtUDP = (Protocol.ClientCommandExtUDP)command;
			if (clientCommandExtUDP == Protocol.ClientCommandExtUDP.CachedBlock)
			{
				CCmdCachedBlock cCmdCachedBlock = new CCmdCachedBlock(packet);
				CClient client = CKernel.ClientsList.GetClient(cCmdCachedBlock.IPClient, 0, 0u, null);
				CKernel.WebCache.AddCachedBlock(cCmdCachedBlock, client);
			}
			else
			{
				CLog.Log(Constants.Log.Verbose, "CLI_UNK_UDP_PACKET", command);
			}
		}
		catch (Exception)
		{
			CLog.Log(Constants.Log.Verbose, "CLI_PAQ_UDP_ERROR", command);
		}
	}

	private void m_ProcessServerUDPPacket(byte command, ref MemoryStream packet)
	{
		try
		{
			m_RemoteIPEndPoint = (IPEndPoint)m_RemoteEndPoint;
			CServer cServer = CKernel.ServersList[BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)(m_RemoteIPEndPoint.Port - 4)];
			switch ((Protocol.ServerCommandUDP)command)
			{
			case Protocol.ServerCommandUDP.GlobalFoundSources:
				cServer?.ProcessSources(packet);
				break;
			case Protocol.ServerCommandUDP.GlobalSearchResult:
				cServer?.ProcessSearchResultsUDP(packet);
				break;
			case Protocol.ServerCommandUDP.GlobalStateResult:
				cServer?.ProcessPingUDP(packet);
				break;
			case Protocol.ServerCommandUDP.DescriptionResult:
				CKernel.ServersList[BitConverter.ToUInt32(m_RemoteIPEndPoint.Address.GetAddressBytes(), 0), (ushort)m_RemoteIPEndPoint.Port]?.ProcessDescriptionUDP(packet);
				break;
			}
		}
		catch
		{
			CLog.Log(Constants.Log.Verbose, "SRV_PAQ_UDP_ERROR", command);
		}
		packet.Close();
		packet = null;
	}

	public void SendPacketUDP(byte[] packet, IPEndPoint remoteHost)
	{
		try
		{
			m_UDPListenerSocket.SendTo(packet, remoteHost);
		}
		catch
		{
		}
	}
}
